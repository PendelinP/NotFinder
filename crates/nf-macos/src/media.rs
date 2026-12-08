//! An embedded AVKit player (AVPlayerView with inline controls) placed as
//! a native subview over the app window's content
//! (docs/specs/32-preview-and-inspector.md §4.8).
//!
//! A native view always draws above the GPU-rendered content, so the app
//! must hide it while anything is drawn over its slot (menus, dialogs).
//! Main thread only.

use std::ffi::c_void;
use std::path::{Path, PathBuf};

use objc2::rc::{Retained, Weak};
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::NSView;
use objc2_av_foundation::{AVPlayer, AVPlayerItem};
use objc2_av_kit::{AVPlayerView, AVPlayerViewControlsStyle};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, NSURL};

/// A player view over a window. Dropping it removes the view.
pub struct NativePlayer {
    view: Retained<AVPlayerView>,
    player: Retained<AVPlayer>,
    parent: Weak<NSView>,
    current: Option<PathBuf>,
    frame: Option<(f64, f64, f64, f64)>,
    hidden: bool,
}

impl NativePlayer {
    /// Create a hidden player view inside `ns_view` (the app window's
    /// content view).
    ///
    /// # Safety
    ///
    /// `ns_view` must point to a live NSView. Call on the main thread.
    pub unsafe fn new(ns_view: *mut c_void) -> Option<NativePlayer> {
        let mtm = MainThreadMarker::new()?;
        // SAFETY: the caller passes a live NSView.
        let parent = unsafe { ns_view.cast::<NSView>().as_ref() }?;
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(10.0, 10.0));
        // SAFETY: plain AppKit/AVKit calls on the main thread.
        unsafe {
            let view = AVPlayerView::initWithFrame(AVPlayerView::alloc(mtm), frame);
            view.setControlsStyle(AVPlayerViewControlsStyle::Inline);
            view.setShowsFullScreenToggleButton(true);
            let player = AVPlayer::new(mtm);
            view.setPlayer(Some(&player));
            view.setHidden(true);
            parent.addSubview(&view);
            Some(NativePlayer {
                view,
                player,
                parent: Weak::from(parent),
                current: None,
                frame: None,
                hidden: true,
            })
        }
    }

    /// The file currently loaded.
    pub fn current(&self) -> Option<&Path> {
        self.current.as_deref()
    }

    /// Load `path` (pausing whatever played before). Video starts playing
    /// muted when `autoplay_muted`; otherwise playback waits for the user.
    pub fn load(&mut self, path: &Path, autoplay_muted: bool) {
        if self.current.as_deref() == Some(path) {
            return;
        }
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        // SAFETY: plain AVFoundation calls on the main thread.
        unsafe {
            self.player.pause();
            let item = AVPlayerItem::playerItemWithURL(&url, mtm);
            self.player.replaceCurrentItemWithPlayerItem(Some(&item));
            self.player.setMuted(autoplay_muted);
            if autoplay_muted {
                self.player.play();
            }
        }
        self.current = Some(path.to_path_buf());
    }

    /// Stop playback and forget the file.
    pub fn unload(&mut self) {
        if self.current.take().is_some() {
            // SAFETY: plain AVFoundation calls on the main thread.
            unsafe {
                self.player.pause();
                self.player.replaceCurrentItemWithPlayerItem(None);
            }
        }
        self.set_visible(false);
    }

    pub fn pause(&self) {
        // SAFETY: plain AVFoundation call on the main thread.
        unsafe { self.player.pause() };
    }

    /// Place the view at `x, y` (top-left origin, points, relative to the
    /// window content) with size `w × h`.
    pub fn set_frame(&mut self, x: f64, y: f64, w: f64, h: f64) {
        if self.frame == Some((x, y, w, h)) {
            return;
        }
        let Some(parent) = self.parent.load() else {
            return;
        };
        let bounds = parent.bounds();
        let y = if parent.isFlipped() {
            y
        } else {
            bounds.size.height - y - h
        };
        self.view.setFrame(NSRect::new(
            NSPoint::new(x, y),
            NSSize::new(w.max(1.0), h.max(1.0)),
        ));
        self.frame = Some((x, y, w, h));
    }

    /// Show or hide the view. Hiding pauses playback.
    pub fn set_visible(&mut self, visible: bool) {
        if self.hidden == !visible {
            return;
        }
        if !visible {
            self.pause();
        }
        self.view.setHidden(!visible);
        self.hidden = !visible;
    }

    pub fn is_visible(&self) -> bool {
        !self.hidden
    }
}

impl Drop for NativePlayer {
    fn drop(&mut self) {
        // SAFETY: plain AppKit/AVFoundation calls on the main thread.
        unsafe {
            self.player.pause();
            self.player.replaceCurrentItemWithPlayerItem(None);
            self.view.removeFromSuperview();
        }
    }
}
