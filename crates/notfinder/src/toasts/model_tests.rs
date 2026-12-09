use super::*;

fn msg(s: &'static str) -> SharedString {
    SharedString::from(s)
}

/// Let a timer run out; returns the next timer, if any.
fn run(t: &mut Toasts, timer: Option<Timer>) -> Option<Timer> {
    t.fire(timer.expect("a timer").ticket)
}

#[test]
fn timed_notice_fades_out_after_six_seconds() {
    let mut t = Toasts::default();
    let hide = t.show_notice(msg("Path copied"), false);
    assert_eq!(hide.map(|h| h.after), Some(AUTO_HIDE));

    let fade = run(&mut t, hide);
    assert_eq!(fade.map(|f| f.after), Some(FADE));
    assert!(t.notice().unwrap().leaving);

    assert_eq!(run(&mut t, fade), None);
    assert!(t.notice().is_none());
}

#[test]
fn sticky_notice_has_no_timer() {
    let mut t = Toasts::default();
    assert_eq!(t.show_notice(msg("Ejecting “USB”…"), true), None);
    assert!(t.notice().unwrap().sticky);
}

#[test]
fn a_new_notice_replaces_the_old_and_its_timer() {
    let mut t = Toasts::default();
    let old = t.show_notice(msg("Copied 1 item"), false);
    let new = t.show_notice(msg("Path copied"), false);
    // The older auto-hide must not hide the newer notice.
    assert_eq!(run(&mut t, old), None);
    assert_eq!(t.notice().unwrap().message, msg("Path copied"));
    assert!(!t.notice().unwrap().leaving);
    assert!(run(&mut t, new).is_some());
}

#[test]
fn a_new_notice_cancels_a_fade_in_progress() {
    let mut t = Toasts::default();
    let hide = t.show_notice(msg("Copied 1 item"), false);
    let fade = run(&mut t, hide);
    t.show_notice(msg("Path copied"), false);
    assert_eq!(run(&mut t, fade), None);
    let card = t.notice().unwrap();
    assert_eq!(card.message, msg("Path copied"));
    assert!(!card.leaving);
}

#[test]
fn a_sticky_notice_replaced_by_a_timed_one_gets_a_timer() {
    let mut t = Toasts::default();
    t.show_notice(msg("Ejecting “USB”…"), true);
    let hide = t.show_notice(msg("Ejected “USB”"), false);
    assert_eq!(hide.map(|h| h.after), Some(AUTO_HIDE));
}

#[test]
fn hovering_pauses_and_leaving_restarts_the_full_timer() {
    let mut t = Toasts::default();
    let hide = t.show_notice(msg("Path copied"), false);
    assert_eq!(t.set_hovered(true), None);
    // The paused timer runs out while hovered: nothing happens.
    assert_eq!(run(&mut t, hide), None);
    assert!(!t.notice().unwrap().leaving);

    let restarted = t.set_hovered(false);
    assert_eq!(restarted.map(|r| r.after), Some(AUTO_HIDE));
    assert!(run(&mut t, restarted).is_some());
    assert!(t.notice().unwrap().leaving);
}

#[test]
fn a_notice_shown_while_hovered_waits_for_the_pointer_to_leave() {
    let mut t = Toasts::default();
    t.show_notice(msg("Copied 1 item"), false);
    t.set_hovered(true);
    assert_eq!(t.show_notice(msg("Path copied"), false), None);
    assert!(t.set_hovered(false).is_some());
}

#[test]
fn hovering_a_sticky_notice_starts_no_timer() {
    let mut t = Toasts::default();
    t.show_notice(msg("Syncing…"), true);
    t.set_hovered(true);
    assert_eq!(t.set_hovered(false), None);
}

#[test]
fn closing_a_notice_fades_it_out() {
    let mut t = Toasts::default();
    let hide = t.show_notice(msg("Syncing…"), true);
    assert_eq!(hide, None);
    let fade = t.close_notice();
    assert_eq!(fade.map(|f| f.after), Some(FADE));
    // A second ✕ during the fade does nothing.
    assert_eq!(t.close_notice(), None);
    run(&mut t, fade);
    assert!(t.notice().is_none());
}

#[test]
fn hovering_does_not_stop_a_fade() {
    let mut t = Toasts::default();
    t.show_notice(msg("Path copied"), false);
    let fade = t.close_notice();
    t.set_hovered(true);
    run(&mut t, fade);
    assert!(t.notice().is_none());
}

#[test]
fn errors_stay_until_closed() {
    let mut t = Toasts::default();
    t.show_error(msg("Couldn't delete 2 items"));
    assert!(t.error().unwrap().sticky);
    let fade = t.close_error();
    assert_eq!(fade.map(|f| f.after), Some(FADE));
    assert!(t.error().unwrap().leaving);
    run(&mut t, fade);
    assert!(t.error().is_none());
}

#[test]
fn a_new_error_replaces_a_fading_one() {
    let mut t = Toasts::default();
    t.show_error(msg("First"));
    let fade = t.close_error();
    t.show_error(msg("Second"));
    run(&mut t, fade);
    let card = t.error().unwrap();
    assert_eq!(card.message, msg("Second"));
    assert!(!card.leaving);
}

#[test]
fn notices_and_errors_are_independent() {
    let mut t = Toasts::default();
    let hide = t.show_notice(msg("Path copied"), false);
    t.show_error(msg("Connection lost"));
    let fade = run(&mut t, hide);
    run(&mut t, fade);
    assert!(t.notice().is_none());
    assert_eq!(t.error().unwrap().message, msg("Connection lost"));
}

#[test]
fn clearing_a_notice_resets_hover() {
    let mut t = Toasts::default();
    t.show_notice(msg("Path copied"), false);
    t.set_hovered(true);
    t.remove_notice();
    // The card is gone, so the next timed notice starts its timer at once.
    assert!(t.show_notice(msg("Copied 1 item"), false).is_some());
}

fn sticky(t: &mut Toasts, s: &'static str) -> ToastId {
    t.show_notice(msg(s), true);
    t.notice().unwrap().id
}

#[test]
fn progress_updates_swap_the_text_in_place() {
    let mut t = Toasts::default();
    let id = sticky(&mut t, "Uploading…");
    assert_eq!(t.update_sticky(id, msg("Uploading… 2 MB")), None);
    let card = t.notice().unwrap();
    assert_eq!(card.message, msg("Uploading… 2 MB"));
    assert_eq!(card.id, id);
    assert!(!card.leaving);
}

#[test]
fn a_closed_sticky_notice_stays_closed_through_progress_updates() {
    let mut t = Toasts::default();
    let id = sticky(&mut t, "Uploading…");
    let fade = t.close_notice();
    run(&mut t, fade);
    t.update_sticky(id, msg("Uploading… 2 MB"));
    assert!(t.notice().is_none());
    // Also while it is still fading out.
    let id = sticky(&mut t, "Syncing…");
    t.close_notice();
    t.update_sticky(id, msg("Syncing… 1 so far"));
    assert!(t.notice().unwrap().leaving);
}

#[test]
fn the_owners_next_notice_shows_after_a_closed_sticky_one() {
    let mut t = Toasts::default();
    sticky(&mut t, "Uploading…");
    let fade = t.close_notice();
    run(&mut t, fade);
    t.show_notice(msg("Uploaded 3 items"), false);
    assert_eq!(t.notice().unwrap().message, msg("Uploaded 3 items"));
    // A later sticky notice is a new one and shows too.
    sticky(&mut t, "Syncing…");
    assert_eq!(t.notice().unwrap().message, msg("Syncing…"));
}

#[test]
fn progress_waits_while_another_notice_shows_then_comes_back() {
    let mut t = Toasts::default();
    let id = sticky(&mut t, "Syncing…");
    let hide = t.show_notice(msg("Path copied"), false);
    assert_eq!(t.update_sticky(id, msg("Syncing… 1 so far")), None);
    assert_eq!(t.update_sticky(id, msg("Syncing… 2 so far")), None);
    // "Path copied" keeps its full 6 s.
    assert_eq!(t.notice().unwrap().message, msg("Path copied"));

    let fade = run(&mut t, hide);
    assert_eq!(run(&mut t, fade), None);
    let card = t.notice().unwrap();
    assert_eq!(card.message, msg("Syncing… 2 so far"));
    assert_eq!(card.id, id);
    assert!(card.sticky && !card.leaving);
}

#[test]
fn waiting_progress_comes_back_after_the_other_notice_is_closed() {
    let mut t = Toasts::default();
    let id = sticky(&mut t, "Uploading…");
    t.show_notice(msg("Path copied"), false);
    t.update_sticky(id, msg("Uploading… 2 MB"));
    let fade = t.close_notice();
    run(&mut t, fade);
    assert_eq!(t.notice().unwrap().message, msg("Uploading… 2 MB"));
}

#[test]
fn a_new_notice_drops_waiting_progress() {
    let mut t = Toasts::default();
    let id = sticky(&mut t, "Syncing…");
    t.show_notice(msg("Path copied"), false);
    t.update_sticky(id, msg("Syncing… 1 so far"));
    // The owner's result (or anyone's notice) replaces the waiting text;
    // the owner's next progress update queues it again.
    let hide = t.show_notice(msg("Synced 3 changes"), false);
    let fade = run(&mut t, hide);
    run(&mut t, fade);
    assert!(t.notice().is_none());
}

#[test]
fn clearing_drops_waiting_progress() {
    let mut t = Toasts::default();
    let id = sticky(&mut t, "Syncing…");
    let hide = t.show_notice(msg("Path copied"), false);
    t.update_sticky(id, msg("Syncing… 1 so far"));
    assert_eq!(t.clear_sticky(id), None);
    assert_eq!(t.notice().unwrap().message, msg("Path copied"));
    let fade = run(&mut t, hide);
    run(&mut t, fade);
    assert!(t.notice().is_none());
}

#[test]
fn progress_shows_at_once_when_no_notice_is_up() {
    let mut t = Toasts::default();
    let id = sticky(&mut t, "Syncing…");
    let hide = t.show_notice(msg("Path copied"), false);
    let fade = run(&mut t, hide);
    run(&mut t, fade);
    t.update_sticky(id, msg("Syncing… 1 so far"));
    assert_eq!(t.notice().unwrap().message, msg("Syncing… 1 so far"));
}

#[test]
fn clearing_takes_down_only_the_callers_sticky_notice() {
    let mut t = Toasts::default();
    let id = sticky(&mut t, "Syncing…");
    t.show_notice(msg("Path copied"), false);
    assert_eq!(t.clear_sticky(id), None);
    assert!(!t.notice().unwrap().leaving);

    let id = sticky(&mut t, "Syncing…");
    let fade = t.clear_sticky(id);
    assert_eq!(fade.map(|f| f.after), Some(FADE));
    run(&mut t, fade);
    assert!(t.notice().is_none());
}

#[test]
fn dismissing_an_error_takes_down_only_that_error() {
    let mut t = Toasts::default();
    let first = t.show_error(msg("Connection lost"));
    let second = t.show_error(msg("Couldn't delete 2 items"));
    assert_eq!(t.dismiss_error(first), None);
    assert!(!t.error().unwrap().leaving);
    assert!(t.dismiss_error(second).is_some());
    assert!(t.error().unwrap().leaving);
}

#[test]
fn a_notice_replacing_a_leaving_one_starts_unhovered() {
    let mut t = Toasts::default();
    t.show_notice(msg("Copied 1 item"), false);
    t.set_hovered(true);
    t.close_notice();
    // The new card is a new element: the pointer may never leave it.
    assert!(t.show_notice(msg("Path copied"), false).is_some());
}

#[test]
fn hovering_without_a_notice_is_ignored() {
    let mut t = Toasts::default();
    assert_eq!(t.set_hovered(true), None);
    t.show_notice(msg("Copied 1 item"), false);
    let fade = t.close_notice();
    t.set_hovered(true);
    run(&mut t, fade);
    assert!(t.show_notice(msg("Path copied"), false).is_some());
}

#[test]
fn hovering_an_error_expands_it_until_the_pointer_leaves() {
    let mut t = Toasts::default();
    t.set_error_hovered(true);
    t.show_error(msg("Couldn't move “a” to “b”: the disk is full"));
    assert!(!t.error_expanded());
    t.set_error_hovered(true);
    assert!(t.error_expanded());
    t.set_error_hovered(false);
    assert!(!t.error_expanded());
    // A fresh error after the old one left starts collapsed.
    t.set_error_hovered(true);
    let fade = t.close_error();
    run(&mut t, fade);
    t.show_error(msg("Connection lost"));
    assert!(!t.error_expanded());
}

#[test]
fn a_closed_sticky_notice_never_comes_back_from_waiting_progress() {
    let mut t = Toasts::default();
    let id = sticky(&mut t, "Syncing…");
    t.show_notice(msg("Path copied"), false);
    t.update_sticky(id, msg("Syncing… 1"));
    // "Path copied" fades; progress arrives meanwhile and shows at once
    // (the old fade's ticket goes stale).
    let fade = t.close_notice();
    t.update_sticky(id, msg("Syncing… 2"));
    assert_eq!(run(&mut t, fade), None);
    // The user closes the progress; when it has faded, nothing comes back.
    let closed = t.close_notice();
    run(&mut t, closed);
    assert!(t.notice().is_none());
}

#[test]
fn progress_of_an_older_sticky_notice_is_dropped_once_a_newer_one_showed() {
    let mut t = Toasts::default();
    let old = sticky(&mut t, "Syncing with iCloud…");
    let new = sticky(&mut t, "Syncing with Dropbox…");
    // The superseded owner's late update must not queue behind the new one.
    t.update_sticky(old, msg("Syncing with iCloud… 1"));
    let fade = t.clear_sticky(new);
    run(&mut t, fade);
    assert!(t.notice().is_none());
}
