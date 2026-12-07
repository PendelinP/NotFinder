//! Background jobs and the progress panel (spec 20 "Progress and
//! cancellation"): every copy, move and undo runs as a job on its own
//! thread; jobs that run longer than half a second show in a floating
//! panel in the bottom-right corner with a ✕ to cancel.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    div, prelude::*, px, relative, App, AppContext, Context, Entity, IntoElement, Render,
    SharedString, Subscription, Window,
};
use nf_core::ops::{CancelToken, Progress};

use super::{messages, Ops};
use crate::theme::ActiveTheme;

/// Jobs appear in the panel once they have run this long.
const SHOW_AFTER: Duration = Duration::from_millis(500);
/// The panel refreshes this often while any job runs.
const REFRESH: Duration = Duration::from_millis(150);
const PANEL_WIDTH: f32 = 340.;

pub struct Job {
    id: u64,
    label: SharedString,
    progress: Arc<Progress>,
    cancel: CancelToken,
    started: Instant,
}

impl Ops {
    fn start_job(&mut self, label: SharedString, cx: &mut Context<Self>) -> (u64, Arc<Progress>, CancelToken) {
        self.next_job += 1;
        let job = Job {
            id: self.next_job,
            label,
            progress: Arc::default(),
            cancel: CancelToken::default(),
            started: Instant::now(),
        };
        let handles = (job.id, job.progress.clone(), job.cancel.clone());
        self.jobs.push(job);
        if self.ticker.is_none() {
            self.ticker = Some(cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(REFRESH).await;
                let running = this
                    .update(cx, |ops, cx| {
                        cx.notify();
                        !ops.jobs.is_empty()
                    })
                    .unwrap_or(false);
                if !running {
                    this.update(cx, |ops, _| ops.ticker = None).ok();
                    break;
                }
            }));
        }
        cx.notify();
        handles
    }

    fn finish_job(&mut self, id: u64, cx: &mut Context<Self>) {
        self.jobs.retain(|job| job.id != id);
        cx.notify();
    }
}

/// Run `work` on its own thread as a job labelled `label`, then `done`
/// with its result on the main thread. The work gets the job's progress
/// counters and cancel flag.
pub fn run_job<T: Send + 'static>(
    cx: &mut App,
    label: impl Into<SharedString>,
    work: impl FnOnce(&Progress, &CancelToken) -> T + Send + 'static,
    done: impl FnOnce(T, &mut App) + 'static,
) {
    let ops = super::ops(cx);
    let label = label.into();
    let (id, progress, cancel) = ops.update(cx, |ops, cx| ops.start_job(label.clone(), cx));
    let (tx, rx) = futures::channel::oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name(format!("nf-job-{id}"))
        .spawn(move || {
            let _ = tx.send(work(&progress, &cancel));
        });
    if let Err(e) = spawned {
        log::error!("can't start a job thread: {e}");
        ops.update(cx, |ops, cx| ops.finish_job(id, cx));
        crate::notices::show_error(cx, format!("Couldn't start “{label}”: {e}"));
        return;
    }
    cx.spawn(async move |cx| {
        let result = rx.await;
        cx.update(|cx| {
            ops.update(cx, |ops, cx| ops.finish_job(id, cx));
            match result {
                Ok(result) => done(result, cx),
                Err(_) => crate::notices::show_error(cx, format!("“{label}” stopped unexpectedly")),
            }
        })
        .ok();
    })
    .detach();
}

/// The floating panel; render it as a child of the workspace root (it
/// positions itself in the bottom-right corner and is empty when no job
/// has run long enough).
pub fn jobs_panel(cx: &mut App) -> Entity<JobsPanel> {
    let ops = super::ops(cx);
    if let Some(panel) = ops.read(cx).panel.clone() {
        return panel;
    }
    let panel = cx.new(|cx| JobsPanel {
        _observe: cx.observe(&ops, |_, _, cx| cx.notify()),
        ops: ops.clone(),
    });
    ops.update(cx, |ops, _| ops.panel = Some(panel.clone()));
    panel
}

pub struct JobsPanel {
    ops: Entity<Ops>,
    _observe: Subscription,
}

impl Render for JobsPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let rows: Vec<_> = self
            .ops
            .read(cx)
            .jobs
            .iter()
            .filter(|job| job.started.elapsed() >= SHOW_AFTER)
            .map(|job| {
                let snapshot = job.progress.snapshot();
                let cancel = job.cancel.clone();
                let cancelling = cancel.is_cancelled();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.))
                            .child(div().flex_1().min_w_0().truncate().child(job.label.clone()))
                            .child(
                                div()
                                    .id(("cancel-job", job.id as usize))
                                    .px(px(4.))
                                    .rounded(px(4.))
                                    .cursor_pointer()
                                    .text_color(theme.text_muted)
                                    .hover(|s| s.bg(theme.hover))
                                    .child("✕")
                                    .on_click(move |_, _, _| cancel.cancel()),
                            ),
                    )
                    .child(
                        div()
                            .h(px(4.))
                            .w_full()
                            .rounded(px(2.))
                            .bg(theme.border)
                            .child(
                                div()
                                    .h_full()
                                    .rounded(px(2.))
                                    .bg(theme.accent)
                                    .w(relative(snapshot.fraction())),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text_muted)
                            .child(if cancelling {
                                "Cancelling…".to_string()
                            } else {
                                messages::progress_detail(&snapshot)
                            }),
                    )
            })
            .collect();
        if rows.is_empty() {
            return div().into_any_element();
        }
        div()
            .id("jobs-panel")
            .absolute()
            .right(px(12.))
            .bottom(crate::status_bar::HEIGHT + px(12.))
            .w(px(PANEL_WIDTH))
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(8.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .shadow_lg()
            .text_size(px(12.))
            .text_color(theme.text)
            .occlude()
            .children(rows)
            .into_any_element()
    }
}
