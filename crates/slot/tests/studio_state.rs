use slot::studio::{Effect, LabelKind, Row, Screen, Studio};
use slot_input::Btn;
use slot_store::{Cart, Platform};

fn cart(platform: Platform, art: bool) -> Cart {
    Cart {
        platform,
        stem: "Probe".into(),
        rom: "Games/GBA/Probe.gba".into(),
        label: art.then(|| "Labels/GBA/Probe.png".into()),
        title: "PROBE".into(),
        code: String::new(),
        shell: None,
        tags: Vec::new(),
    }
}

fn gba() -> Studio {
    Studio::new(cart(Platform::Gba, true), true)
}

fn to_row(s: &mut Studio, row: Row) {
    while s.row() != Some(row) {
        s.press(Btn::Down);
    }
}

mod worn_logo {
    use super::*;

    #[test]
    fn only_a_recolored_worn_logo_is_saved_on_close() {
        {
            let mut s = gba();
            s.adopt_logo([1, 2, 3]);
            s.wheel_arrived();
            assert!(!s.recolored());
            s.ground = Some([4, 5, 6]);
            assert!(s.recolored());
        }
        {
            let mut s = gba();
            s.wheel_arrived();
            assert!(!s.rows().contains(&Row::LabelColor));
            s.ground = Some([4, 5, 6]);
            assert!(!s.recolored());
        }
        {
            let mut s = gba();
            s.adopt_logo([1, 2, 3]);
            s.wheel_arrived();
            s.art_arrived(true, false);
            s.applied(LabelKind::Real);
            assert!(!s.rows().contains(&Row::LabelColor));
            assert!(!s.recolored());
        }
    }
}

fn sheet_at(s: &mut Studio, kind: LabelKind) {
    to_row(s, Row::Label);
    s.press(Btn::A);
    while s.sheet.get(match s.screen {
        Screen::Sheet { at } => at,
        _ => usize::MAX,
    }) != Some(&kind)
    {
        s.press(if kind == LabelKind::Hand {
            Btn::Left
        } else {
            Btn::Down
        });
    }
}

#[test]
fn leaving_mid_write_applies_nothing() {
    let mut s = gba();
    s.art_arrived(true, true);
    sheet_at(&mut s, LabelKind::Hand);
    assert_eq!(s.press(Btn::A), Some(Effect::Write));
    s.press(Btn::B);
    assert_eq!(s.written(), None);
}
