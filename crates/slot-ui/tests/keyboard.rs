use slot_input::Btn;
use slot_ui::{Keyboard, Layout, Typed};

fn general(text: &str) -> Keyboard {
    Keyboard::new(Layout::General, "T", None, text)
}

fn selected(kb: &Keyboard) -> String {
    kb.label(kb.rows()[kb.row()][kb.col()])
}

fn press(kb: &mut Keyboard, buttons: &[Btn]) {
    for b in buttons {
        kb.press(*b);
    }
}

fn select(kb: &mut Keyboard, label: &str) {
    for r in 0..kb.rows().len() {
        while kb.row() != r {
            press(kb, &[Btn::Down]);
        }
        for _ in 0..kb.rows()[r].len() {
            if selected(kb) == label {
                return;
            }
            press(kb, &[Btn::Right]);
        }
    }
    panic!("no key {label}");
}

#[test]
fn start_and_done_return_the_text_untrimmed() {
    let mut kb = general(" a ");
    assert_eq!(kb.press(Btn::Start), Typed::Done(" a ".into()));
    let mut kb = general(" a ");
    select(&mut kb, "Done");
    assert_eq!(kb.press(Btn::A), Typed::Done(" a ".into()));
}
