//! Devices: the startup disk ("Macintosh HD" at `/`) and every mounted
//! volume in `/Volumes` (except `nobrowse` mounts). Re-scanned every 1.5 s
//! in the background (spec 13 "Live updates").

use std::time::Duration;

use gpui::{
    div, App, Context, EventEmitter, Global, IntoElement, ParentElement, Render, SharedString,
    Styled, Task, Window,
};
use nf_core::volumes::{list_volumes, Volume, DEFAULT_BOOT_NAME};

use super::{render_item, SectionContext, SidebarEvent, SidebarItem, SidebarSection};
use crate::pane::TabLocation;

const POLL: Duration = Duration::from_millis(1500);

/// The startup disk's display name, learned from `/Volumes`.
struct BootVolumeName(String);

impl Global for BootVolumeName {}

/// The startup disk's name ("Macintosh HD" until `/Volumes` was read).
pub fn boot_volume_name(cx: &App) -> String {
    cx.try_global::<BootVolumeName>()
        .map(|g| g.0.clone())
        .unwrap_or_else(|| DEFAULT_BOOT_NAME.to_string())
}

pub struct Devices {
    volumes: Vec<Volume>,
    context: SectionContext,
    _poll: Task<()>,
}

impl EventEmitter<SidebarEvent> for Devices {}

impl Devices {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let poll = cx.spawn(async move |this, cx| loop {
            let volumes = cx
                .background_executor()
                .spawn(async { list_volumes() })
                .await;
            let alive = this
                .update(cx, |this, cx| {
                    if this.volumes != volumes {
                        if let Some(boot) = volumes.iter().find(|v| v.is_boot) {
                            cx.set_global(BootVolumeName(boot.name.clone()));
                        }
                        this.volumes = volumes;
                        cx.notify();
                    }
                })
                .is_ok();
            if !alive {
                break;
            }
            cx.background_executor().timer(POLL).await;
        });
        let boot = Volume {
            name: DEFAULT_BOOT_NAME.into(),
            path: "/".into(),
            is_boot: true,
        };
        Devices {
            volumes: vec![boot],
            context: SectionContext::default(),
            _poll: poll,
        }
    }
}

impl SidebarSection for Devices {
    fn id(&self) -> &'static str {
        "devices"
    }

    fn title(&self) -> SharedString {
        "Devices".into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }
}

impl Render for Devices {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = self
            .volumes
            .clone()
            .into_iter()
            .map(|volume| {
                let item = SidebarItem {
                    id: SharedString::from(format!("volume-{}", volume.path.display())).into(),
                    label: volume.name.clone().into(),
                    path: Some(volume.path.clone()),
                    glyph: None,
                    location: TabLocation::Local(volume.path.clone()),
                };
                let location = item.location.clone();
                let on_click = cx
                    .listener(move |_, _, _, cx| cx.emit(SidebarEvent::Navigate(location.clone())));
                render_item(&item, &self.context, cx, on_click)
            })
            .collect();
        div().flex().flex_col().gap_px().children(rows)
    }
}
