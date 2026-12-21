//! Bonjour browsing through macOS's DNS-SD API (`dns_sd.h`, part of
//! libSystem): the service types of [`Service::ALL`] are browsed, every
//! new instance is resolved once to its host name, port and TXT record.
//!
//! Everything runs on one thread: the browse and resolve connections are
//! polled together and their callbacks run inside
//! `DNSServiceProcessResult` on that thread. If mDNSResponder goes away
//! (or the network stack restarts), the browsers are started again.
//!
//! macOS 15 and later ask the user before an app may browse the local
//! network; a refusal arrives as `kDNSServiceErr_PolicyDenied` and is
//! reported as [`Event::Denied`].

use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::hosts::{Event, Service};
use crate::Sink;

type DNSServiceRef = *mut c_void;
type DNSServiceFlags = u32;
type DNSServiceErrorType = i32;

type BrowseReply = extern "C" fn(
    DNSServiceRef,
    DNSServiceFlags,
    u32,
    DNSServiceErrorType,
    *const c_char,
    *const c_char,
    *const c_char,
    *mut c_void,
);
type ResolveReply = extern "C" fn(
    DNSServiceRef,
    DNSServiceFlags,
    u32,
    DNSServiceErrorType,
    *const c_char,
    *const c_char,
    u16,
    u16,
    *const u8,
    *mut c_void,
);

extern "C" {
    fn DNSServiceBrowse(
        sd_ref: *mut DNSServiceRef,
        flags: DNSServiceFlags,
        interface_index: u32,
        regtype: *const c_char,
        domain: *const c_char,
        callback: BrowseReply,
        context: *mut c_void,
    ) -> DNSServiceErrorType;
    fn DNSServiceResolve(
        sd_ref: *mut DNSServiceRef,
        flags: DNSServiceFlags,
        interface_index: u32,
        name: *const c_char,
        regtype: *const c_char,
        domain: *const c_char,
        callback: ResolveReply,
        context: *mut c_void,
    ) -> DNSServiceErrorType;
    fn DNSServiceRefSockFD(sd_ref: DNSServiceRef) -> i32;
    fn DNSServiceProcessResult(sd_ref: DNSServiceRef) -> DNSServiceErrorType;
    fn DNSServiceRefDeallocate(sd_ref: DNSServiceRef);
}

const FLAGS_ADD: DNSServiceFlags = 0x2;
const NO_ERROR: DNSServiceErrorType = 0;
/// `kDNSServiceErr_PolicyDenied`: the Local Network privacy setting.
const POLICY_DENIED: DNSServiceErrorType = -65570;

/// How long one poll waits, so a stop request is noticed quickly.
const POLL_MS: i32 = 250;
/// A resolve that hasn't answered by then is given up (the instance is
/// resolved again when it is announced again).
const RESOLVE_TIMEOUT: Duration = Duration::from_secs(8);
/// Pause before starting the browsers again after a failure.
const RETRY: Duration = Duration::from_secs(5);

pub(crate) fn spawn(sink: Sink, stop: Arc<AtomicBool>) {
    let spawned = std::thread::Builder::new()
        .name("nf-bonjour".into())
        .spawn(move || run(&sink, &stop));
    if let Err(err) = spawned {
        log::warn!("Bonjour: can't start: {err}");
    }
}

fn run(sink: &Sink, stop: &AtomicBool) {
    while !stop.load(Ordering::Relaxed) {
        // SAFETY: `session` owns every DNS-SD reference it creates and
        // deallocates them when it ends; callbacks only run inside
        // `DNSServiceProcessResult` on this thread.
        unsafe { session(sink, stop) };
        sleep_unless_stopped(RETRY, stop);
    }
}

fn sleep_unless_stopped(total: Duration, stop: &AtomicBool) {
    let until = Instant::now() + total;
    while Instant::now() < until && !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(POLL_MS as u64));
    }
}

/// Shared by the callbacks of one session.
struct State {
    sink: Sink,
    /// Interfaces each instance is announced on, by service and name.
    present: HashMap<(Service, String), HashSet<u32>>,
    /// Instances announced since the last poll, to resolve.
    to_resolve: Vec<Pending>,
}

struct Pending {
    service: Service,
    instance: String,
    regtype: CString,
    domain: CString,
    interface: u32,
}

/// What a browse callback gets as its context.
struct BrowseContext {
    service: Service,
    state: *mut State,
}

/// What a resolve callback gets as its context.
struct ResolveContext {
    service: Service,
    instance: String,
    state: *mut State,
    done: bool,
}

/// A running resolve. `context` is owned (from `Box::into_raw`) and freed
/// after the reference is deallocated.
struct Resolving {
    sd_ref: DNSServiceRef,
    context: *mut ResolveContext,
    started: Instant,
}

impl Resolving {
    unsafe fn finish(self) {
        DNSServiceRefDeallocate(self.sd_ref);
        drop(Box::from_raw(self.context));
    }
}

/// Browse until stopped or until the connection to mDNSResponder breaks.
unsafe fn session(sink: &Sink, stop: &AtomicBool) {
    let state: *mut State = Box::into_raw(Box::new(State {
        sink: sink.clone(),
        present: HashMap::new(),
        to_resolve: Vec::new(),
    }));
    let mut browsers: Vec<(DNSServiceRef, *mut BrowseContext)> = Vec::new();
    for service in Service::ALL {
        let context = Box::into_raw(Box::new(BrowseContext { service, state }));
        let regtype = CString::new(service.type_name()).expect("no NUL in service types");
        let domain = CString::new("local.").expect("no NUL");
        let mut sd_ref: DNSServiceRef = std::ptr::null_mut();
        let err = DNSServiceBrowse(
            &mut sd_ref,
            0,
            0,
            regtype.as_ptr(),
            domain.as_ptr(),
            on_browse,
            context.cast(),
        );
        match err {
            NO_ERROR => {
                browsers.push((sd_ref, context));
                continue;
            }
            POLICY_DENIED => sink(Event::Denied),
            err => log::warn!("Bonjour: can't browse {}: error {err}", service.type_name()),
        }
        drop(Box::from_raw(context));
    }
    let mut resolving: Vec<Resolving> = Vec::new();
    let mut broken = browsers.is_empty();
    while !broken && !stop.load(Ordering::Relaxed) {
        for pending in std::mem::take(&mut (*state).to_resolve) {
            if let Some(r) = start_resolve(pending, state) {
                resolving.push(r);
            }
        }
        let refs: Vec<DNSServiceRef> = browsers
            .iter()
            .map(|(sd, _)| *sd)
            .chain(resolving.iter().map(|r| r.sd_ref))
            .collect();
        let mut fds: Vec<libc::pollfd> = refs
            .iter()
            .map(|&sd| libc::pollfd {
                fd: DNSServiceRefSockFD(sd),
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        let ready = libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, POLL_MS);
        if ready > 0 {
            for (i, fd) in fds.iter().enumerate() {
                if fd.revents & (libc::POLLIN | libc::POLLERR | libc::POLLHUP) == 0 {
                    continue;
                }
                let err = DNSServiceProcessResult(refs[i]);
                if err != NO_ERROR {
                    if i < browsers.len() {
                        log::warn!("Bonjour: browsing stopped (error {err}), starting again");
                        broken = true;
                    } else if let Some(r) = resolving.get(i - browsers.len()) {
                        (*r.context).done = true;
                    }
                }
            }
        }
        let (finished, running): (Vec<Resolving>, Vec<Resolving>) = resolving
            .into_iter()
            .partition(|r| (*r.context).done || r.started.elapsed() >= RESOLVE_TIMEOUT);
        resolving = running;
        for r in finished {
            r.finish();
        }
    }
    for r in resolving {
        r.finish();
    }
    for (sd_ref, context) in browsers {
        DNSServiceRefDeallocate(sd_ref);
        drop(Box::from_raw(context));
    }
    drop(Box::from_raw(state));
}

unsafe fn start_resolve(pending: Pending, state: *mut State) -> Option<Resolving> {
    let Ok(name) = CString::new(pending.instance.clone()) else {
        return None;
    };
    let context = Box::into_raw(Box::new(ResolveContext {
        service: pending.service,
        instance: pending.instance,
        state,
        done: false,
    }));
    let mut sd_ref: DNSServiceRef = std::ptr::null_mut();
    let err = DNSServiceResolve(
        &mut sd_ref,
        0,
        pending.interface,
        name.as_ptr(),
        pending.regtype.as_ptr(),
        pending.domain.as_ptr(),
        on_resolve,
        context.cast(),
    );
    if err != NO_ERROR {
        log::debug!(
            "Bonjour: can't resolve {}: error {err}",
            (*context).instance
        );
        drop(Box::from_raw(context));
        return None;
    }
    Some(Resolving {
        sd_ref,
        context,
        started: Instant::now(),
    })
}

unsafe fn text(ptr: *const c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        CStr::from_ptr(ptr).to_string_lossy().into_owned()
    }
}

extern "C" fn on_browse(
    _sd_ref: DNSServiceRef,
    flags: DNSServiceFlags,
    interface: u32,
    error: DNSServiceErrorType,
    name: *const c_char,
    regtype: *const c_char,
    domain: *const c_char,
    context: *mut c_void,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `context` is the session's BrowseContext, alive until
        // its reference is deallocated; the strings are valid for the call.
        let context = unsafe { &*(context as *const BrowseContext) };
        let state = unsafe { &mut *context.state };
        if error == POLICY_DENIED {
            (state.sink)(Event::Denied);
            return;
        }
        if error != NO_ERROR {
            log::debug!("Bonjour: browse error {error}");
            return;
        }
        let instance = unsafe { text(name) };
        let key = (context.service, instance.to_lowercase());
        if flags & FLAGS_ADD != 0 {
            let interfaces = state.present.entry(key).or_default();
            let first = interfaces.is_empty();
            interfaces.insert(interface);
            if first {
                // SAFETY: as above.
                let (regtype, domain) =
                    unsafe { (CStr::from_ptr(regtype), CStr::from_ptr(domain)) };
                state.to_resolve.push(Pending {
                    service: context.service,
                    instance,
                    regtype: regtype.to_owned(),
                    domain: domain.to_owned(),
                    interface,
                });
            }
        } else if let Some(interfaces) = state.present.get_mut(&key) {
            interfaces.remove(&interface);
            if interfaces.is_empty() {
                state.present.remove(&key);
                (state.sink)(Event::ServiceDown {
                    service: context.service,
                    instance,
                });
            }
        }
    }));
}

extern "C" fn on_resolve(
    _sd_ref: DNSServiceRef,
    _flags: DNSServiceFlags,
    _interface: u32,
    error: DNSServiceErrorType,
    _fullname: *const c_char,
    host_target: *const c_char,
    port: u16,
    txt_len: u16,
    txt: *const u8,
    context: *mut c_void,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `context` is a live ResolveContext (see `start_resolve`);
        // `txt` points at `txt_len` bytes for the duration of the call.
        let context = unsafe { &mut *(context as *mut ResolveContext) };
        if context.done {
            return;
        }
        context.done = true;
        if error != NO_ERROR {
            log::debug!("Bonjour: can't resolve {}: error {error}", context.instance);
            return;
        }
        let state = unsafe { &mut *context.state };
        let key = (context.service, context.instance.to_lowercase());
        if !state.present.contains_key(&key) {
            return; // gone again meanwhile
        }
        let host = unsafe { text(host_target) };
        let record = if txt.is_null() || txt_len == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(txt, txt_len as usize) }
        };
        (state.sink)(Event::ServiceUp {
            service: context.service,
            instance: context.instance.clone(),
            host: crate::hosts::trim_host(&host).to_string(),
            port: u16::from_be(port),
            txt: parse_txt(record),
        });
    }));
}

/// A DNS TXT record: length-prefixed `key=value` strings (a string
/// without `=` is a key with an empty value). Malformed tails are ignored.
pub fn parse_txt(record: &[u8]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = record;
    while let Some((&len, tail)) = rest.split_first() {
        let len = len as usize;
        if len > tail.len() {
            break;
        }
        let entry = String::from_utf8_lossy(&tail[..len]);
        rest = &tail[len..];
        if entry.is_empty() {
            continue;
        }
        let (key, value) = entry.split_once('=').unwrap_or((&entry, ""));
        out.push((key.to_string(), value.to_string()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn txt_records() {
        let record = b"\x0cmodel=Xserve\x05flag1\x00\x05a=b=c\xff";
        assert_eq!(
            parse_txt(record),
            [
                ("model".to_string(), "Xserve".to_string()),
                ("flag1".to_string(), String::new()),
                ("a".to_string(), "b=c".to_string()),
            ]
        );
        assert!(parse_txt(&[]).is_empty());
    }
}
