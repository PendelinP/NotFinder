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
fn a_closed_sticky_notice_comes_back_with_its_next_update() {
    let mut t = Toasts::default();
    t.show_notice(msg("Syncing 1 of 10…"), true);
    let fade = t.close_notice();
    run(&mut t, fade);
    t.show_notice(msg("Syncing 2 of 10…"), true);
    assert_eq!(t.notice().unwrap().message, msg("Syncing 2 of 10…"));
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
    t.clear_notice();
    // The card is gone, so the next timed notice starts its timer at once.
    assert!(t.show_notice(msg("Copied 1 item"), false).is_some());
}
