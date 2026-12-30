//! Android phones under Devices (spec 41 §1–2): the USB registry is read
//! every 2 seconds off the main thread; the sidebar changes only when the
//! set of phones does. A click opens the phone in a new tab, or explains
//! what to change on the phone when it isn't set up for file transfer.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{App, Context, Global, SharedString, Window};
use nf_core::vfs::Vfs;
use nf_i18n::{tf, tr};
use nf_mtp::{DeviceId, PhoneDevice, PhoneError, UsbMode};

use crate::actions::remote::OpenPhone;
use crate::pane::location::RemoteLocation;
use crate::pane::TabLocation;
use crate::sidebar::extra::{set_extra_rows, ExtraRow, Slot};
use crate::workspace::Workspace;

/// The same cadence as the sidebar's drive rescan.
const POLL: Duration = Duration::from_secs(2);

/// The phones shown now.
#[derive(Default)]
struct Phones(Vec<PhoneDevice>);

impl Global for Phones {}

/// Start polling (once, at startup).
pub fn start(cx: &mut App) {
    cx.set_global(Phones::default());
    cx.spawn(async move |cx| loop {
        let devices = cx
            .background_executor()
            .spawn(async { nf_mtp::list_devices() })
            .await;
        if cx.update(|cx| apply(devices, cx)).is_err() {
            break; // The app is quitting.
        }
        cx.background_executor().timer(POLL).await;
    })
    .detach();
}

fn apply(devices: Vec<PhoneDevice>, cx: &mut App) {
    if !changed(&cx.global::<Phones>().0, &devices) {
        return;
    }
    log::info!(
        "phones: {:?}",
        devices.iter().map(|d| d.name.as_str()).collect::<Vec<_>>()
    );
    let rows = devices.iter().map(row).collect();
    cx.set_global(Phones(devices));
    set_extra_rows(cx, Slot::Devices, rows);
}

/// Whether the sidebar must be redrawn: a phone came or went, or reports a
/// different name, identity or USB mode.
fn changed(old: &[PhoneDevice], new: &[PhoneDevice]) -> bool {
    let key = |d: &PhoneDevice| (d.id.clone(), d.name.clone(), d.mode);
    old.len() != new.len() || old.iter().map(key).ne(new.iter().map(key))
}

fn row(device: &PhoneDevice) -> ExtraRow {
    let id = device.id.as_str().to_string();
    let mut tooltip = tf!("{}\nAndroid phone (MTP) on USB", device.name);
    if device.mode == UsbMode::NoFileTransfer {
        tooltip.push_str(tr("\nNot set up for file transfer"));
    }
    ExtraRow {
        id: SharedString::from(format!("phone-{id}")),
        label: device.name.clone().into(),
        glyph: "📱",
        tooltip: tooltip.into(),
        on_click: Rc::new(move |window: &mut Window, cx: &mut App| {
            let id = id.clone();
            window.dispatch_action(Box::new(OpenPhone { id }), cx);
        }),
        menu: None,
    }
}

/// Open the phone `id` in a new tab of the active pane. Opening starts its
/// MTP session in the background; problems (another app holds the phone,
/// the wrong USB mode) go to the error toast.
pub fn open(id: &str, window: &mut Window, cx: &mut Context<Workspace>) {
    let device = cx
        .global::<Phones>()
        .0
        .iter()
        .find(|d| d.id.as_str() == id)
        .cloned();
    let Some(device) = device else {
        crate::notices::show(cx, tr("The phone isn\u{2019}t connected any more."));
        return;
    };
    if device.mode == UsbMode::NoFileTransfer {
        let error = PhoneError::NotInFileTransferMode {
            device: device.name.clone(),
        };
        super::errors::show_text(cx, error.to_string());
        return;
    }
    let id = DeviceId::new(device.id.as_str());
    let open = cx
        .background_executor()
        .spawn(async move { nf_mtp::open(&id) });
    cx.spawn_in(window, async move |ws, cx| {
        let result = open.await;
        ws.update_in(cx, |ws, window, cx| match result {
            Ok(phone) => {
                super::errors::clear(cx);
                let vfs: Arc<dyn Vfs> = phone;
                let location = TabLocation::Remote(RemoteLocation {
                    vfs,
                    path: "/".into(),
                });
                ws.open_in_new_tab(location, None, window, cx);
            }
            Err(error) => super::errors::show_text(cx, error.to_string()),
        })
        .ok();
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phone(id: &str, name: &str, mode: UsbMode) -> PhoneDevice {
        PhoneDevice {
            id: DeviceId::from_serial(id),
            name: name.into(),
            vendor: "Google".into(),
            vendor_id: 0x18d1,
            product_id: 0x4ee1,
            mode,
        }
    }

    #[test]
    fn redraws_only_when_the_set_changes() {
        let a = phone("A", "Pixel 8", UsbMode::FileTransfer);
        let b = phone("B", "Galaxy", UsbMode::FileTransfer);
        let just_a = vec![a.clone()];
        let both = vec![a.clone(), b];
        assert!(!changed(&[], &[]));
        assert!(changed(&[], &just_a));
        assert!(!changed(&both, &both.clone()));
        assert!(changed(&both, &just_a));
        let mut renamed = a.clone();
        renamed.name = "Pixel 8 Pro".into();
        assert!(changed(&just_a, &[renamed]));
        let mut charging = a.clone();
        charging.mode = UsbMode::NoFileTransfer;
        assert!(changed(&just_a, std::slice::from_ref(&charging)));
        // A product id change alone (same phone, same mode) is no redraw.
        let mut other_pid = a;
        other_pid.product_id = 0x4ee2;
        assert!(!changed(&just_a, &[other_pid]));
        assert!(row(&charging)
            .tooltip
            .contains("Not set up for file transfer"));
    }

    #[test]
    fn rows_are_phones() {
        let row = row(&phone("A", "Pixel 8", UsbMode::FileTransfer));
        assert_eq!(row.label.as_ref(), "Pixel 8");
        assert_eq!(row.glyph, "📱");
        assert_eq!(row.tooltip.as_ref(), "Pixel 8\nAndroid phone (MTP) on USB");
        assert!(row.menu.is_none());
    }
}
