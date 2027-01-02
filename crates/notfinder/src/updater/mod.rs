//! The updater (docs/specs/28-updater.md): checks GitHub for a newer
//! release once per launch, offers it in the update toast and in Settings ›
//! Software Update, and installs it in place.
//!
//! The state is one global ([`UpdaterGlobal`]) shared by the update toast
//! (`toast.rs`) and Settings. Builds that aren't signed with a Developer ID
//! can't replace themselves; they offer "Download manually" instead
//! (decision 5).
//!
//! Debug builds skip the automatic check (so development runs don't spend
//! GitHub's rate limit); set `NF_UPDATE_CHECK=1` to force it. The manual
//! check in Settings always works. `NF_FAKE_UPDATE=v9.9.9` (debug builds)
//! pretends that release was found, to look at the update toast and Settings.

mod github;
mod install;
pub mod toast;
pub mod version;

use gpui::{App, Global};

pub use github::Release;

/// What Settings › Software Update shows (spec 34 §4.7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Failed,
    Installing(Release),
}

/// The main window's update toast (spec 28 "Update toast").
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UpdateToast {
    #[default]
    Hidden,
    Available(Release),
    Downloading(Release),
    Failed {
        reason: String,
        url: String,
    },
}

#[derive(Default)]
pub struct UpdaterGlobal {
    pub status: Status,
    pub toast: UpdateToast,
    /// Signed by a Developer team, so it can install in place. Unknown
    /// until the background check finishes.
    can_self_update: Option<bool>,
    launch_check_done: bool,
}

impl Global for UpdaterGlobal {}

fn global(cx: &App) -> &UpdaterGlobal {
    cx.global::<UpdaterGlobal>()
}

fn change(cx: &mut App, f: impl FnOnce(&mut UpdaterGlobal)) {
    f(cx.global_mut::<UpdaterGlobal>());
    cx.refresh_windows();
}

/// Set up the state, find out whether this build can update itself, and
/// check once when the first main window opens.
pub fn init(cx: &mut App) {
    cx.set_global(UpdaterGlobal::default());
    if let Some(tag) = std::env::var("NF_FAKE_UPDATE")
        .ok()
        .filter(|_| cfg!(debug_assertions))
    {
        let release = Release::for_tag(&tag, None);
        change(cx, |g| {
            g.status = Status::Available(release.clone());
            g.toast = UpdateToast::Available(release);
        });
    }
    let signed = cx
        .background_executor()
        .spawn(async { install::can_self_update() });
    cx.spawn(async move |cx| {
        let signed = signed.await;
        cx.update(|cx| change(cx, |g| g.can_self_update = Some(signed)))
            .ok();
    })
    .detach();
    cx.observe_new::<crate::workspace::Workspace>(|_, _, cx| {
        if global(cx).launch_check_done {
            return;
        }
        cx.global_mut::<UpdaterGlobal>().launch_check_done = true;
        let forced = std::env::var_os("NF_UPDATE_CHECK").is_some();
        if !cfg!(debug_assertions) || forced {
            cx.defer(|cx| check(false, cx));
        }
    })
    .detach();
}

pub fn status(cx: &App) -> &Status {
    &global(cx).status
}

/// Whether "Install & Relaunch" can install in place (false until known).
pub fn can_self_update(cx: &App) -> bool {
    global(cx).can_self_update == Some(true)
}

fn dismissed_file() -> std::path::PathBuf {
    crate::paths::support_dir().join("update-dismissed.txt")
}

/// Check GitHub in the background. A manual check (Settings) shows its
/// progress and failures and shows the update toast even for a dismissed
/// version; the automatic one is silent unless it finds something new.
pub fn check(manual: bool, cx: &mut App) {
    if matches!(status(cx), Status::Checking | Status::Installing(_)) {
        return;
    }
    if manual {
        change(cx, |g| g.status = Status::Checking);
    }
    let task = cx.background_executor().spawn(async move {
        let dismissed = std::fs::read_to_string(dismissed_file())
            .ok()
            .map(|s| s.trim().to_string());
        (github::latest_release(), dismissed)
    });
    cx.spawn(async move |cx| {
        let (result, dismissed) = task.await;
        cx.update(|cx| match result {
            Ok(release) if version::is_newer(&release.tag, version::CURRENT) => {
                let show = manual || dismissed.as_deref() != Some(release.tag.as_str());
                change(cx, |g| {
                    g.status = Status::Available(release.clone());
                    if show && !matches!(g.toast, UpdateToast::Downloading(_)) {
                        g.toast = UpdateToast::Available(release);
                    }
                });
            }
            Ok(_) => change(cx, |g| g.status = Status::UpToDate),
            Err(e) => {
                log::info!("update check failed: {e:#}");
                change(cx, |g| {
                    g.status = if manual { Status::Failed } else { Status::Idle }
                });
            }
        })
        .ok();
    })
    .detach();
}

/// ✕ on the Available update toast: hide it and remember the tag.
pub fn dismiss(cx: &mut App) {
    if let UpdateToast::Available(release) = &global(cx).toast {
        let tag = release.tag.clone();
        cx.background_executor()
            .spawn(async move {
                if let Err(e) = crate::paths::write_atomic(&dismissed_file(), tag.as_bytes()) {
                    log::warn!("can't remember the dismissed update: {e}");
                }
            })
            .detach();
    }
    hide_toast(cx);
}

/// Hide the update toast without remembering anything (Later on
/// Available, ✕ on Failed).
pub fn hide_toast(cx: &mut App) {
    change(cx, |g| g.toast = UpdateToast::Hidden);
}

/// Open `url` in the browser and hide the update toast.
pub fn download_manually(url: &str, cx: &mut App) {
    cx.open_url(url);
    hide_toast(cx);
}

fn available_release(cx: &App) -> Option<Release> {
    match (&global(cx).status, &global(cx).toast) {
        (Status::Available(release), _) | (_, UpdateToast::Available(release)) => {
            Some(release.clone())
        }
        _ => None,
    }
}

/// Update / Install & Relaunch: download, verify and install the release
/// that was found, then quit so the helper can swap the app. Builds that
/// can't replace themselves open the release page instead.
pub fn install(cx: &mut App) {
    if matches!(global(cx).toast, UpdateToast::Downloading(_)) {
        return;
    }
    let Some(release) = available_release(cx) else {
        return;
    };
    if !can_self_update(cx) {
        download_manually(&release.page_url, cx);
        return;
    }
    change(cx, |g| {
        g.status = Status::Installing(release.clone());
        g.toast = UpdateToast::Downloading(release.clone());
    });
    let work = cx.background_executor().spawn({
        let release = release.clone();
        async move {
            let prepared = install::prepare(&release)?;
            install::launch_helper(&prepared, &release)
        }
    });
    cx.spawn(async move |cx| {
        let result = work.await;
        cx.update(|cx| match result {
            // The helper is waiting, so without asking.
            Ok(()) => crate::app::quit::now(cx),
            Err(e) => change(cx, |g| {
                g.status = Status::Available(release.clone());
                g.toast = UpdateToast::Failed {
                    reason: e.to_string(),
                    url: release.dmg_url.clone(),
                };
            }),
        })
        .ok();
    })
    .detach();
}
