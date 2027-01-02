//! Native file drags (spec 15): dragging items out of NotFinder as file
//! URLs (an NSDraggingSession on the window's view, so any app or NotFinder
//! itself can take them), the cursor badge for drops into NotFinder, and
//! the modifier keys held at drop time.
//!
//! Everything here runs on the main thread with a valid `NSView` pointer
//! (the window's content view, from raw-window-handle).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyObject, Bool, Imp, ProtocolObject, Sel};
use objc2::{
    define_class, msg_send, sel, AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSApplication, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession,
    NSDraggingSource, NSEvent, NSEventModifierFlags, NSEventType, NSPasteboard, NSView,
    NSWorkspace,
};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};

use crate::files::file_url;
use crate::promises;

/// Size of each item's icon under the pointer, and the offset between
/// items so a multi-item drag reads as a stack.
const ICON_SIZE: f64 = 48.0;
const STACK_OFFSET: f64 = 6.0;

#[derive(Default)]
struct SourceIvars {
    on_end: RefCell<Option<Box<dyn FnOnce()>>>,
    /// The view the drag started in (it never sees the mouse-up).
    view: Cell<usize>,
    paths: Vec<PathBuf>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; no Drop impl.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = SourceIvars]
    struct FileDragSource;

    // SAFETY: no safety requirements.
    unsafe impl NSObjectProtocol for FileDragSource {}

    // SAFETY: the signatures match NSDraggingSource.
    unsafe impl NSDraggingSource for FileDragSource {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operation_mask(
            &self,
            _session: &NSDraggingSession,
            context: NSDraggingContext,
        ) -> NSDragOperation {
            if context == NSDraggingContext::WithinApplication {
                NSDragOperation::Copy | NSDragOperation::Move | NSDragOperation::Generic
            } else {
                // Other apps only ever get a copy; originals are never
                // moved or deleted by a drag out.
                NSDragOperation::Copy
            }
        }

        #[unsafe(method(draggingSession:endedAtPoint:operation:))]
        fn ended(
            &self,
            _session: &NSDraggingSession,
            _point: NSPoint,
            _operation: NSDragOperation,
        ) {
            self.finish();
        }
    }
);

impl FileDragSource {
    fn finish(&self) {
        release_mouse(self.ivars().view.get() as *mut c_void);
        if let Some(on_end) = self.ivars().on_end.borrow_mut().take() {
            on_end();
        }
        CURRENT_SOURCE.with(|current| current.borrow_mut().take());
    }
}

/// The drag session swallowed the mouse-up the view was waiting for: give
/// it one far outside the window, so nothing stays pressed and nothing is
/// clicked.
fn release_mouse(view: *mut c_void) {
    if view.is_null() {
        return;
    }
    // SAFETY: `view` is the live NSView the drag started in.
    let view: &NSView = unsafe { &*(view as *const NSView) };
    let Some(window) = view.window() else {
        return;
    };
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        NSEventType::LeftMouseUp,
        NSPoint::new(-10_000.0, -10_000.0),
        NSEventModifierFlags::empty(),
        0.0,
        window.windowNumber(),
        None,
        0,
        1,
        0.0,
    );
    if let Some(event) = event {
        // SAFETY: -[NSResponder mouseUp:] takes an NSEvent.
        let _: () = unsafe { msg_send![view, mouseUp: &*event] };
    }
}

thread_local! {
    /// The source of the running drag, kept alive until it ends.
    static CURRENT_SOURCE: RefCell<Option<Retained<FileDragSource>>> = const { RefCell::new(None) };
    /// See [`simulating`].
    static SIMULATING: Cell<bool> = const { Cell::new(false) };
}

/// Run `send`, which sends the app a made-up mouse event: a file drag it
/// begins has no native session, which would follow the real pointer. All
/// else is the same, until [`end_simulated`].
pub(crate) fn simulating(send: impl FnOnce()) {
    SIMULATING.set(true);
    send();
    SIMULATING.set(false);
}

/// What the running file drag carries (none: no drag is running).
pub fn dragged_paths() -> Vec<PathBuf> {
    CURRENT_SOURCE.with(|current| {
        let source = current.borrow();
        source
            .as_ref()
            .map_or(Vec::new(), |s| s.ivars().paths.clone())
    })
}

/// End the drag begun while [`simulating`]. Returns false if there is none.
pub(crate) fn end_simulated() -> bool {
    let source = CURRENT_SOURCE.with(|current| current.borrow().clone());
    if let Some(source) = &source {
        source.finish();
    }
    source.is_some()
}

/// Whether a native file drag started by NotFinder is running.
pub fn is_dragging() -> bool {
    CURRENT_SOURCE.with(|current| current.borrow().is_some())
}

/// Start a native drag of `paths` from the current mouse event (call it
/// while handling a left-mouse-dragged event). `on_end` runs when the
/// session ends, wherever the items were dropped (the view gets a
/// synthetic mouse-up outside the window first, since the session
/// swallows the real one). Returns false
/// if no drag could start.
///
/// # Safety
/// `ns_view` must point to a live `NSView` in a window.
pub unsafe fn begin_file_drag(
    ns_view: *mut c_void,
    paths: &[PathBuf],
    on_end: Box<dyn FnOnce()>,
) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    if paths.is_empty() || ns_view.is_null() || is_dragging() {
        return false;
    }
    autoreleasepool(|_| {
        let source = FileDragSource::alloc(mtm).set_ivars(SourceIvars {
            on_end: RefCell::new(Some(on_end)),
            view: Cell::new(ns_view as usize),
            paths: paths.to_vec(),
        });
        // SAFETY: NSObject's init.
        let source: Retained<FileDragSource> = unsafe { msg_send![super(source), init] };
        // SAFETY: the caller guarantees a live NSView.
        let view: &NSView = unsafe { &*(ns_view as *const NSView) };
        if !SIMULATING.get() && !begin_session(view, paths, &source, mtm) {
            return false;
        }
        CURRENT_SOURCE.with(|current| *current.borrow_mut() = Some(source));
        // While the button is down, GPUI repeats the last mouse move every
        // 16 ms (to scroll while selecting), until the mouse-up that the
        // session swallows. The repeats would claim the pointer is still
        // where the drag began, and the drop highlight would flicker between
        // there and where it really is. GPUI is still handling the mouse
        // move, so this one only stops the repeats; the app gets its own
        // when the session ends.
        release_mouse(ns_view);
        true
    })
}

/// The native part of [`begin_file_drag`]. Returns false if the app isn't
/// handling a mouse event that can become a drag.
fn begin_session(
    view: &NSView,
    paths: &[PathBuf],
    source: &FileDragSource,
    mtm: MainThreadMarker,
) -> bool {
    let Some(event) = NSApplication::sharedApplication(mtm).currentEvent() else {
        return false;
    };
    if !matches!(
        event.r#type(),
        NSEventType::LeftMouseDragged | NSEventType::LeftMouseDown
    ) {
        return false;
    }
    let at = view.convertPoint_fromView(event.locationInWindow(), None);
    let down = if view.isFlipped() { 1.0 } else { -1.0 };
    let workspace = NSWorkspace::sharedWorkspace();
    let items: Vec<Retained<NSDraggingItem>> = paths
        .iter()
        .enumerate()
        .map(|(i, path)| {
            let writer = ProtocolObject::from_retained(file_url(path));
            let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), &writer);
            let icon = workspace.iconForFile(&NSString::from_str(&path.to_string_lossy()));
            let offset = (i.min(8)) as f64 * STACK_OFFSET;
            let frame = NSRect::new(
                NSPoint::new(
                    at.x - ICON_SIZE / 2.0 + offset,
                    at.y - ICON_SIZE / 2.0 + down * offset,
                ),
                NSSize::new(ICON_SIZE, ICON_SIZE),
            );
            let contents: &AnyObject = &icon;
            // SAFETY: an NSImage is valid dragging contents.
            unsafe { item.setDraggingFrame_contents(frame, Some(contents)) };
            item
        })
        .collect();
    let session = view.beginDraggingSessionWithItems_event_source(
        &NSArray::from_retained_slice(&items),
        &event,
        ProtocolObject::from_ref(source),
    );
    session.setAnimatesToStartingPositionsOnCancelOrFail(true);
    true
}

/// Modifier keys held right now (for drops: ⌥ copies, ⌘ moves).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeldModifiers {
    pub option: bool,
    pub command: bool,
}

pub fn held_modifiers() -> HeldModifiers {
    let flags = objc2_app_kit::NSEvent::modifierFlags_class();
    HeldModifiers {
        option: flags.contains(NSEventModifierFlags::Option),
        command: flags.contains(NSEventModifierFlags::Command),
    }
}

/// What a drop at the pointer would do, for the cursor badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropBadge {
    /// Plain arrow: a drop does nothing here, or is refused with a notice.
    None,
    /// "+" badge.
    Copy,
    /// Plain arrow.
    Move,
}

impl DropBadge {
    /// The badge of a drop on a folder with the keys `held` (00-decisions
    /// #2). `same_volume`: the items are on the folder's volume; `None`
    /// while nobody knows, which only matters without a key.
    pub fn for_drop(held: HeldModifiers, same_volume: Option<bool>) -> DropBadge {
        match same_volume {
            _ if held.option => DropBadge::Copy,
            _ if held.command => DropBadge::Move,
            Some(true) => DropBadge::Move,
            Some(false) => DropBadge::Copy,
            None => DropBadge::None,
        }
    }
}

thread_local! {
    /// What the app chose while it handled the current drag update.
    static DROP_BADGE: Cell<DropBadge> = const { Cell::new(DropBadge::None) };
    /// The drag over the window brings nothing that NotFinder takes.
    static REFUSED: Cell<bool> = const { Cell::new(false) };
}
static HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);
static ORIGINAL_ENTERED: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_UPDATED: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_PERFORM: AtomicUsize = AtomicUsize::new(0);

/// Set the badge of the drag update being handled. Call it from the app's
/// drag-move handling whenever the pointer is over the drop target: every
/// update starts over with [`DropBadge::None`].
pub fn set_drop_badge(badge: DropBadge) {
    DROP_BADGE.set(badge);
}

/// The operation that shows `badge`, out of those the drag's source allows
/// (while ⌘ is held only `Generic`, for ⌥ only `Copy`, for a link perhaps
/// only `Link`). AppKit doesn't deliver a drop after an operation that isn't
/// allowed or `None`, and the app wants every drop, if only to say why it
/// refuses it.
fn operation(badge: DropBadge, allowed: NSDragOperation) -> NSDragOperation {
    let wanted: &[NSDragOperation] = match badge {
        DropBadge::None => &[NSDragOperation::Generic, NSDragOperation::Move],
        DropBadge::Move => &[NSDragOperation::Move, NSDragOperation::Generic],
        DropBadge::Copy => &[],
    };
    let others = [
        NSDragOperation::Copy,
        NSDragOperation::Link,
        NSDragOperation::Generic,
    ];
    wanted
        .iter()
        .chain(&others)
        .copied()
        .find(|op| allowed.contains(*op))
        .unwrap_or(NSDragOperation::Copy)
}

type DragHandler = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize;
type DropHandler = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> Bool;

pub(crate) struct InfoIvars {
    pasteboard: Retained<NSPasteboard>,
    location: NSPoint,
    allowed: NSDragOperation,
}

define_class!(
    // The part of NSDraggingInfo that GPUI and this file ask for.
    // SAFETY: NSObject has no subclassing requirements; no Drop impl.
    #[unsafe(super = NSObject)]
    #[ivars = InfoIvars]
    pub(crate) struct DraggingInfo;

    impl DraggingInfo {
        #[unsafe(method_id(draggingPasteboard))]
        fn pasteboard(&self) -> Retained<NSPasteboard> {
            self.ivars().pasteboard.clone()
        }

        #[unsafe(method(draggingLocation))]
        fn location(&self) -> NSPoint {
            self.ivars().location
        }

        #[unsafe(method(draggingSourceOperationMask))]
        fn allowed(&self) -> NSDragOperation {
            self.ivars().allowed
        }
    }
);

impl DraggingInfo {
    pub(crate) fn new(
        pasteboard: Retained<NSPasteboard>,
        location: NSPoint,
        allowed: NSDragOperation,
    ) -> Retained<DraggingInfo> {
        let info = DraggingInfo::alloc().set_ivars(InfoIvars {
            pasteboard,
            location,
            allowed,
        });
        // SAFETY: NSObject's init.
        unsafe { msg_send![super(info), init] }
    }
}

/// A pasteboard of its own that holds `paths` as GPUI reads them.
pub(crate) fn pasteboard_with(paths: &[PathBuf]) -> Retained<NSPasteboard> {
    let names: Vec<_> = paths
        .iter()
        .map(|p| NSString::from_str(&p.to_string_lossy()))
        .collect();
    let names = NSArray::from_retained_slice(&names);
    let kind = NSString::from_str(promises::FILENAMES);
    let pasteboard = crate::pasteboard::own_pasteboard();
    // SAFETY: an array of strings is a property list, and what this type holds.
    unsafe {
        pasteboard.declareTypes_owner(&NSArray::from_slice(&[&*kind]), None);
        pasteboard.setPropertyList_forType(&names, &kind);
    }
    pasteboard
}

/// Let GPUI handle the update, which has the app choose a badge, and answer
/// with that badge's operation.
unsafe fn answer(
    slot: &AtomicUsize,
    this: *mut AnyObject,
    sel: Sel,
    info: *mut AnyObject,
) -> usize {
    let raw = slot.load(Ordering::Relaxed);
    if raw == 0 {
        return NSDragOperation::Copy.0;
    }
    DROP_BADGE.set(DropBadge::None);
    // SAFETY: `raw` is the original implementation of this selector, which
    // has exactly this signature (`-(NSDragOperation)dragging…:(id)info`).
    let original: DragHandler = unsafe { std::mem::transmute::<usize, DragHandler>(raw) };
    if unsafe { original(this, sel, info) } == NSDragOperation::None.0 {
        return NSDragOperation::None.0;
    }
    // SAFETY: `info` is the NSDraggingInfo AppKit passed in.
    let allowed: NSDragOperation = unsafe { msg_send![info, draggingSourceOperationMask] };
    let badge = match DROP_BADGE.get() {
        // The other app writes the file, so there is nothing to move.
        DropBadge::Move if promises::dragged() => DropBadge::Copy,
        badge => badge,
    };
    operation(badge, allowed).0
}

unsafe extern "C-unwind" fn badge_entered(
    this: *mut AnyObject,
    sel: Sel,
    info: *mut AnyObject,
) -> usize {
    // SAFETY: AppKit's own arguments: an NSDraggingInfo.
    let pasteboard: Retained<NSPasteboard> = unsafe { msg_send![info, draggingPasteboard] };
    let promised = promises::entered(&pasteboard);
    if promised.is_empty() {
        // SAFETY: as above.
        let operation = unsafe { answer(&ORIGINAL_ENTERED, this, sel, info) };
        REFUSED.set(operation == NSDragOperation::None.0);
        return operation;
    }
    REFUSED.set(false);
    // GPUI turns away a drag without finished files.
    let files = pasteboard_with(&promised);
    // SAFETY: as above; the stand-in answers all that is asked of it.
    unsafe {
        let location: NSPoint = msg_send![info, draggingLocation];
        let allowed: NSDragOperation = msg_send![info, draggingSourceOperationMask];
        let stand_in = DraggingInfo::new(files.clone(), location, allowed);
        let info = Retained::as_ptr(&stand_in).cast_mut().cast();
        let operation = answer(&ORIGINAL_ENTERED, this, sel, info);
        // Nobody uses the pasteboard after this.
        let _: () = msg_send![&*files, releaseGlobally];
        operation
    }
}

/// Keep the promised files at hand while GPUI runs the app's drop handler.
unsafe extern "C-unwind" fn promises_perform(
    this: *mut AnyObject,
    sel: Sel,
    info: *mut AnyObject,
) -> Bool {
    let raw = ORIGINAL_PERFORM.load(Ordering::Relaxed);
    if raw == 0 {
        return Bool::NO;
    }
    // SAFETY: AppKit's own arguments: an NSDraggingInfo.
    let pasteboard: Retained<NSPasteboard> = unsafe { msg_send![info, draggingPasteboard] };
    promises::dropping(&pasteboard);
    // SAFETY: `raw` is the original implementation of this selector, which
    // has exactly this signature (`-(BOOL)performDragOperation:(id)info`).
    let original: DropHandler = unsafe { std::mem::transmute::<usize, DropHandler>(raw) };
    unsafe { original(this, sel, info) }
}

unsafe extern "C-unwind" fn badge_updated(
    this: *mut AnyObject,
    sel: Sel,
    info: *mut AnyObject,
) -> usize {
    if REFUSED.get() {
        // GPUI would say yes to it after all.
        return NSDragOperation::None.0;
    }
    // SAFETY: AppKit's own arguments.
    unsafe { answer(&ORIGINAL_UPDATED, this, sel, info) }
}

/// Let the app choose the drag badge (copy "+" or move) for drops on this
/// view's window, and let promised files in (`promises.rs`): the window's `draggingEntered:` / `draggingUpdated:` run
/// as before, then report the badge set with [`set_drop_badge`]. (GPUI has
/// them on its window class, not on the view.) Installed once per process,
/// for all windows of that class.
///
/// # Safety
/// `ns_view` must point to a live `NSView`.
pub unsafe fn install_drop_badge_hook(ns_view: *mut c_void) {
    if ns_view.is_null() || HOOK_INSTALLED.load(Ordering::Relaxed) {
        return;
    }
    // SAFETY: the caller guarantees a live NSView.
    let view: &NSView = unsafe { &*(ns_view as *const NSView) };
    let Some(window) = view.window() else {
        return;
    };
    HOOK_INSTALLED.store(true, Ordering::Relaxed);
    let object: &AnyObject = &window;
    let class = object.class();
    let hooks: [(Sel, &AtomicUsize, DragHandler); 2] = [
        (sel!(draggingEntered:), &ORIGINAL_ENTERED, badge_entered),
        (sel!(draggingUpdated:), &ORIGINAL_UPDATED, badge_updated),
    ];
    for (sel, slot, hook) in hooks {
        let Some(method) = class.instance_method(sel) else {
            continue;
        };
        // SAFETY: replacing an implementation with one of the same
        // signature; the old one is kept and called first.
        let hook: Imp = unsafe { std::mem::transmute::<DragHandler, Imp>(hook) };
        let previous = unsafe { method.set_implementation(hook) };
        slot.store(previous as usize, Ordering::Relaxed);
    }
    if let Some(method) = class.instance_method(sel!(performDragOperation:)) {
        // SAFETY: as above.
        let hook: Imp = unsafe { std::mem::transmute::<DropHandler, Imp>(promises_perform) };
        let previous = unsafe { method.set_implementation(hook) };
        ORIGINAL_PERFORM.store(previous as usize, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What NotFinder's own drags and Finder's allow.
    const FILES: NSDragOperation = NSDragOperation(
        NSDragOperation::Copy.0 | NSDragOperation::Move.0 | NSDragOperation::Generic.0,
    );

    #[test]
    fn keys_win_over_volumes() {
        let held = |option, command| HeldModifiers { option, command };
        let badge = DropBadge::for_drop;
        assert_eq!(badge(held(false, false), Some(true)), DropBadge::Move);
        assert_eq!(badge(held(false, false), Some(false)), DropBadge::Copy);
        assert_eq!(badge(held(false, false), None), DropBadge::None);
        assert_eq!(badge(held(true, false), Some(true)), DropBadge::Copy);
        assert_eq!(badge(held(false, true), Some(false)), DropBadge::Move);
        // As the drop itself: ⌥ wins.
        assert_eq!(badge(held(true, true), None), DropBadge::Copy);
    }

    #[test]
    fn only_a_copy_shows_the_plus() {
        assert_eq!(operation(DropBadge::Copy, FILES), NSDragOperation::Copy);
        assert_eq!(operation(DropBadge::Move, FILES), NSDragOperation::Move);
        assert_eq!(operation(DropBadge::None, FILES), NSDragOperation::Generic);
    }

    #[test]
    fn answers_with_an_operation_the_source_allows() {
        // ⌘ held: moves.
        let command = NSDragOperation::Generic;
        assert_eq!(operation(DropBadge::Move, command), command);
        assert_eq!(operation(DropBadge::None, command), command);
        // ⌥ held, or an app that only lets its files be copied.
        for badge in [DropBadge::Copy, DropBadge::Move, DropBadge::None] {
            let copy = NSDragOperation::Copy;
            assert_eq!(operation(badge, copy), copy);
            // A browser that only lets its address be linked.
            let link = NSDragOperation::Link;
            assert_eq!(operation(badge, link), link);
        }
        // Promised files are copied, whatever key is held.
        assert_eq!(operation(DropBadge::Copy, command), command);
    }
}
