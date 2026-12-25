use super::*;

const Z: usize = 0x5A;
const X: usize = 0x58;
const C: usize = 0x43;
const V: usize = 0x56;
const TAB: usize = 0x09;
const LSHIFT: usize = 0xA0;
const LCTRL: usize = 0xA2;
const RCTRL: usize = 0xA3;
const LALT: usize = 0xA4;
const RALT: usize = 0xA5;

const HERE: Windows = Windows {
    foreground: 10,
    focus: 11,
};

fn at(now: u64) -> Moment {
    Moment {
        now,
        windows: HERE,
        others_down: false,
        caret: false,
        reserved: false,
    }
}

fn held(now: u64) -> Moment {
    Moment {
        others_down: true,
        ..at(now)
    }
}

/// Z = slot 0, X = slot 1, Ctrl = slot 2, with a fresh answer at t = 1000.
fn setup(kind: FocusKind) -> SingleKeys {
    let mut s = SingleKeys::default();
    s.bind(&[
        (Trigger::Key(Z as u8), 0),
        (Trigger::Key(X as u8), 1),
        (Trigger::Ctrl, 2),
    ]);
    assert!(s.gate.answer(s.gate.epoch(), kind, HERE, 1000));
    s
}

fn refresh(s: &mut SingleKeys, now: u64) {
    s.gate.answer(s.gate.epoch(), FocusKind::NotText, HERE, now);
}

fn tap(s: &mut SingleKeys, vk: usize, p: Physical, now: u64) -> Option<usize> {
    let down = s.key_down(vk, p, at(now));
    let up = s.key_up(vk, p, at(now + 50));
    down.fire.or(up.fire)
}

#[test]
fn fires_outside_a_text_field_and_consumes_press_and_release() {
    let mut s = setup(FocusKind::NotText);
    let d = s.key_down(Z, Physical::Key, at(1100));
    assert_eq!((d.swallow, d.fire), (true, Some(0)));
    let d = s.key_up(Z, Physical::Key, at(1150));
    assert_eq!((d.swallow, d.fire), (true, None));
}

#[test]
fn a_text_or_password_field_keeps_the_key() {
    let mut s = setup(FocusKind::Text);
    let d = s.key_down(Z, Physical::Key, at(1100));
    assert_eq!((d.swallow, d.fire), (false, None));
    assert!(!s.key_up(Z, Physical::Key, at(1150)).swallow);
}

#[test]
fn unknown_focus_or_no_answer_keeps_the_key() {
    let mut s = setup(FocusKind::Unknown);
    assert_eq!(tap(&mut s, Z, Physical::Key, 1100), None);
    let mut s = SingleKeys::default();
    s.bind(&[(Trigger::Key(Z as u8), 0)]);
    assert_eq!(tap(&mut s, Z, Physical::Key, 1100), None);
}

#[test]
fn an_old_answer_is_not_trusted() {
    let mut s = setup(FocusKind::NotText);
    assert_eq!(tap(&mut s, Z, Physical::Key, 1000 + FOCUS_TTL_MS + 1), None);
}

#[test]
fn minutes_of_silence_in_a_field_change_nothing() {
    let mut s = setup(FocusKind::Text);
    for now in [2_000, 600_000] {
        s.gate.answer(s.gate.epoch(), FocusKind::Text, HERE, now);
        assert_eq!(tap(&mut s, Z, Physical::Key, now), None);
    }
}

#[test]
fn typing_right_after_a_click_is_safe() {
    let mut s = setup(FocusKind::NotText);
    s.mouse_button(1100);
    assert_eq!(tap(&mut s, Z, Physical::Key, 1101), None);
}

#[test]
fn answers_to_outdated_questions_are_discarded() {
    let mut s = setup(FocusKind::NotText);
    let asked = s.gate.epoch();
    s.mouse_button(1100);
    assert!(!s.gate.answer(asked, FocusKind::NotText, HERE, 1300));
    assert!(s.gate.settled(1100 + SETTLE_MS));
    assert!(!s.gate.settled(1100 + SETTLE_MS - 1));
    assert_eq!(tap(&mut s, Z, Physical::Key, 1310), None);
}

#[test]
fn a_different_window_or_focused_child_is_unknown() {
    let mut s = setup(FocusKind::NotText);
    for windows in [
        Windows {
            foreground: 99,
            ..HERE
        },
        Windows { focus: 99, ..HERE },
        Windows::default(),
    ] {
        let d = s.key_down(
            Z,
            Physical::Key,
            Moment {
                windows,
                ..at(1100)
            },
        );
        assert_eq!(d.fire, None);
        s.key_up(Z, Physical::Key, at(1101));
        refresh(&mut s, 1102);
    }
}

#[test]
fn caret_reserved_keys_and_chords_keep_the_key() {
    for m in [
        Moment {
            caret: true,
            ..at(1100)
        },
        Moment {
            reserved: true,
            ..at(1100)
        },
        held(1100),
    ] {
        let mut s = setup(FocusKind::NotText);
        let d = s.key_down(Z, Physical::Key, m);
        assert_eq!((d.swallow, d.fire), (false, None));
    }
}

#[test]
fn holding_a_key_fires_once() {
    let mut s = setup(FocusKind::NotText);
    assert_eq!(s.key_down(Z, Physical::Key, at(1100)).fire, Some(0));
    for t in [1600, 1633, 1666] {
        let d = s.key_down(Z, Physical::Key, at(t));
        assert_eq!((d.swallow, d.fire), (true, None));
    }
}

#[test]
fn a_press_begun_in_a_field_stays_with_the_application() {
    let mut s = setup(FocusKind::Text);
    assert!(!s.key_down(Z, Physical::Key, at(1100)).swallow);
    s.focus_changed(1200);
    refresh(&mut s, 1400);
    let repeat = s.key_down(Z, Physical::Key, at(1600));
    assert_eq!((repeat.swallow, repeat.fire), (false, None));
    assert!(!s.key_up(Z, Physical::Key, at(1650)).swallow);
}

#[test]
fn a_delivered_key_invalidates_the_focus() {
    // "/" opens a search box on many sites; the next letter must be typed.
    let mut s = setup(FocusKind::NotText);
    assert!(s.key_down(0xBF, Physical::Key, at(1100)).refocus);
    s.key_up(0xBF, Physical::Key, at(1110));
    assert_eq!(tap(&mut s, Z, Physical::Key, 1130), None);
}

#[test]
fn ctrl_tapped_alone_fires_on_release() {
    for vk in [LCTRL, RCTRL] {
        let mut s = setup(FocusKind::NotText);
        let down = s.key_down(vk, Physical::Ctrl, at(1100));
        assert_eq!((down.swallow, down.fire), (false, None));
        let up = s.key_up(vk, Physical::Ctrl, at(1180));
        assert_eq!((up.swallow, up.fire), (false, Some(2)));
    }
}

#[test]
fn alt_and_shift_taps_and_the_menu_mask() {
    for (trigger, physical, vk, mask) in [
        (Trigger::Alt, Physical::Alt, LALT, true),
        (Trigger::Shift, Physical::Shift, LSHIFT, false),
    ] {
        let mut s = setup(FocusKind::NotText);
        s.bind(&[(trigger, 0)]);
        assert_eq!(s.key_down(vk, physical, at(1100)).mask_menu, mask);
        assert_eq!(s.key_up(vk, physical, at(1150)).fire, Some(0));
    }
}

#[test]
fn no_menu_mask_while_typing() {
    let mut s = setup(FocusKind::Text);
    s.bind(&[(Trigger::Alt, 0)]);
    assert!(!s.key_down(LALT, Physical::Alt, at(1100)).mask_menu);
}

#[test]
fn ctrl_chords_never_fire_in_any_release_order() {
    for other in [C, V, Z, TAB] {
        for ctrl_first_up in [true, false] {
            let mut s = setup(FocusKind::NotText);
            s.key_down(LCTRL, Physical::Ctrl, at(1100));
            let d = s.key_down(other, Physical::Key, held(1120));
            assert_eq!((d.swallow, d.fire), (false, None), "{other:#x}");
            let (a, b) = if ctrl_first_up {
                (
                    s.key_up(LCTRL, Physical::Ctrl, held(1150)),
                    s.key_up(other, Physical::Key, at(1160)),
                )
            } else {
                (
                    s.key_up(other, Physical::Key, held(1150)),
                    s.key_up(LCTRL, Physical::Ctrl, at(1160)),
                )
            };
            assert_eq!(
                (a.fire, b.fire, a.swallow, b.swallow),
                (None, None, false, false)
            );
        }
    }
}

#[test]
fn two_modifiers_and_alt_gr_never_fire() {
    let mut s = setup(FocusKind::NotText);
    s.key_down(LCTRL, Physical::Ctrl, at(1100));
    s.key_down(LSHIFT, Physical::Shift, held(1110));
    assert_eq!(s.key_up(LSHIFT, Physical::Shift, held(1150)).fire, None);
    assert_eq!(s.key_up(LCTRL, Physical::Ctrl, at(1160)).fire, None);
    // AltGr on ABNT2: an invented left Ctrl, then right Alt.
    refresh(&mut s, 1200);
    s.key_down(LCTRL, Physical::OtherModifier, at(1210));
    s.key_down(RALT, Physical::OtherModifier, held(1210));
    assert_eq!(
        s.key_up(LCTRL, Physical::OtherModifier, held(1290)).fire,
        None
    );
    assert_eq!(s.key_up(RALT, Physical::OtherModifier, at(1290)).fire, None);
}

#[test]
fn mouse_click_and_wheel_spoil_a_tap() {
    let mut s = setup(FocusKind::NotText);
    s.key_down(LCTRL, Physical::Ctrl, at(1100));
    s.mouse_button(1120);
    refresh(&mut s, 1300);
    assert_eq!(s.key_up(LCTRL, Physical::Ctrl, at(1350)).fire, None);
    s.key_down(LCTRL, Physical::Ctrl, at(1400));
    s.wheel();
    assert_eq!(s.key_up(LCTRL, Physical::Ctrl, at(1450)).fire, None);
}

#[test]
fn a_long_or_repeating_modifier_is_not_a_tap() {
    let mut s = setup(FocusKind::NotText);
    s.key_down(LCTRL, Physical::Ctrl, at(1100));
    for t in [1600, 1650, 1700] {
        assert_eq!(
            s.key_down(LCTRL, Physical::Ctrl, at(t)),
            Decision::default()
        );
    }
    refresh(&mut s, 1900);
    assert_eq!(
        s.key_up(LCTRL, Physical::Ctrl, at(1101 + TAP_MAX_MS)).fire,
        None
    );
}

#[test]
fn a_window_switch_while_a_modifier_is_down_cancels_the_tap() {
    let mut s = setup(FocusKind::NotText);
    s.key_down(LCTRL, Physical::Ctrl, at(1100));
    s.focus_changed(1150);
    refresh(&mut s, 1300);
    assert_eq!(s.key_up(LCTRL, Physical::Ctrl, at(1350)).fire, None);
}

#[test]
fn a_release_consumed_elsewhere_allows_the_next_press() {
    let mut s = setup(FocusKind::NotText);
    s.key_down(Z, Physical::Key, at(1100));
    assert!(s.is_held_consumed(Z));
    s.released_elsewhere(Z);
    assert!(!s.is_held_consumed(Z));
    assert_eq!(tap(&mut s, Z, Physical::Key, 1200), Some(0));
}

#[test]
fn unbound_modifiers_and_keys_do_nothing() {
    let mut s = setup(FocusKind::NotText);
    assert_eq!(tap(&mut s, LSHIFT, Physical::Shift, 1100), None);
    assert_eq!(tap(&mut s, C, Physical::Key, 1200), None);
    s.bind(&[]);
    assert!(!s.has_bindings());
}
