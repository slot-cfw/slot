use slot::input::android::{android_btn, key_btn, AndroidKeys, AndroidTouch};
use slot_input::{Btn, InputSource, RawEvent};
use slot_retro::TouchPoint;

#[test]
fn every_android_key_maps_by_keycode_or_scancode() {
    {
        let table = [
            (19, Btn::Up),
            (20, Btn::Down),
            (21, Btn::Left),
            (22, Btn::Right),
            (96, Btn::A),
            (97, Btn::B),
            (99, Btn::X),
            (100, Btn::Y),
            (102, Btn::L1),
            (103, Btn::R1),
            (104, Btn::L2),
            (105, Btn::R2),
            (108, Btn::Start),
            (109, Btn::Select),
            (110, Btn::Menu),
        ];
        for (code, btn) in table {
            assert_eq!(android_btn(code), Some(btn), "keycode {code}");
        }
        assert_eq!(android_btn(3), None);
    }
    {
        let consumes = |code| key_btn(code, 0).is_some();
        assert!(consumes(4));
        assert!(consumes(110));
        assert!(consumes(96));
        assert!(!consumes(3));
        assert!(!consumes(26));
        assert!(!consumes(999));
    }
    {
        for code in [0, 96, 999] {
            assert_eq!(key_btn(code, 754), Some(Btn::F1));
            assert_eq!(key_btn(code, 753), Some(Btn::F2));
        }
        assert_eq!(key_btn(96, 304), Some(Btn::A));
        let mut keys = AndroidKeys::new();
        keys.press(Btn::F1, true, 0);
        keys.press(Btn::F1, true, 1);
        keys.press(Btn::F1, false, 0);
        assert_eq!(
            keys.poll(0),
            vec![RawEvent::Down(Btn::F1), RawEvent::Up(Btn::F1)]
        );
    }
    {
        for code in [0, 96, 999] {
            assert_eq!(key_btn(code, 751), Some(Btn::Lc));
            assert_eq!(key_btn(code, 752), Some(Btn::Rc));
        }
    }
}

#[test]
fn held_android_inputs_press_once_and_release() {
    {
        let mut keys = AndroidKeys::new();
        keys.key(96, true, 0);
        keys.key(96, true, 1);
        keys.key(96, true, 2);
        assert_eq!(keys.poll(0), vec![RawEvent::Down(Btn::A)]);
        keys.key(96, false, 0);
        assert_eq!(keys.poll(0), vec![RawEvent::Up(Btn::A)]);
    }
    {
        let mut keys = AndroidKeys::new();
        keys.axes(1.0, 0.0, 0.0, 0.0);
        assert_eq!(keys.poll(0), vec![RawEvent::Down(Btn::Right)]);
        keys.axes(1.0, 0.0, 0.0, 0.0);
        assert!(keys.poll(0).is_empty(), "a held hat pressed twice");
        keys.axes(0.0, -1.0, 0.0, 0.0);
        let events = keys.poll(0);
        assert!(events.contains(&RawEvent::Up(Btn::Right)));
        assert!(events.contains(&RawEvent::Down(Btn::Up)));
        keys.axes(0.0, 0.0, 0.0, 0.0);
        assert_eq!(keys.poll(0), vec![RawEvent::Up(Btn::Up)]);
    }
}

#[test]
fn losing_focus_closes_the_lid_once() {
    let mut keys = AndroidKeys::new();
    keys.set_focused(false);
    keys.set_resumed(false);
    assert_eq!(keys.poll(0), vec![RawEvent::Down(Btn::Lid)]);
    keys.set_resumed(true);
    assert!(keys.poll(0).is_empty(), "the lid opened without focus");
    keys.set_focused(true);
    assert_eq!(keys.poll(0), vec![RawEvent::Up(Btn::Lid)]);
}

#[test]
fn pausing_releases_held_buttons() {
    let mut keys = AndroidKeys::new();
    keys.key(96, true, 0);
    keys.axes(1.0, 0.0, 0.0, 0.0);
    keys.poll(0);
    keys.set_resumed(false);
    let events = keys.poll(0);
    assert!(events.contains(&RawEvent::Up(Btn::A)));
    assert!(events.contains(&RawEvent::Up(Btn::Right)));
    assert_eq!(events.last(), Some(&RawEvent::Down(Btn::Lid)));
    keys.set_resumed(true);
    keys.poll(0);
    keys.key(96, true, 0);
    assert_eq!(keys.poll(0), vec![RawEvent::Down(Btn::A)]);
}

#[test]
fn a_tap_shorter_than_a_frame_still_lands() {
    let mut touch = AndroidTouch::default();
    touch.press((480.0, 320.0), (960, 640));
    touch.release();
    assert_eq!(touch.poll(), Some(TouchPoint::at(0.5, 0.5)));
    assert_eq!(touch.poll(), None);
}
