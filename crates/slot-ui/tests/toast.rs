use slot_ui::{Canvas, Draw, Hud, HudKind, TexId, Toast, ALARM_BAND_H, OUT_W};

fn band(h: &Hud, now: u64) -> Option<(f32, f32, [f32; 4])> {
    let mut out = Vec::new();
    h.draw(Canvas::FRAMED, now, &mut out);
    out.iter().rev().find_map(|d| match d {
        Draw::Rect {
            y, w, h, colour, ..
        } if *w == OUT_W as f32 && *h == ALARM_BAND_H => Some((*y, *h, *colour)),
        _ => None,
    })
}

#[test]
fn the_card_alarm_stays_visible_with_the_right_message() {
    {
        let mut h = Hud::new();
        h.set_alarm(true, 1_000);
        assert!(
            band(&h, 3_600_000).is_some(),
            "the alarm went away by itself"
        );
        h.set_alarm(false, 3_600_001);
        let mut out = Vec::new();
        h.draw(Canvas::FRAMED, 3_600_002, &mut out);
        assert!(out.is_empty(), "the alarm outlived a write that landed");
    }
    {
        let mut h = Hud::new();
        h.set_alarm(true, 0);
        h.show(HudKind::Volume, 50, false, 1_000);
        let mut out = Vec::new();
        h.draw(Canvas::FRAMED, 1_100, &mut out);
        let alarm = out
            .iter()
            .position(|d| matches!(d, Draw::Rect { h, .. } if *h == ALARM_BAND_H))
            .expect("the bar hid the alarm");
        assert!(alarm > 0, "the bar was not drawn under the alarm");
        assert!(
            out[alarm + 1..]
                .iter()
                .all(|d| matches!(d, Draw::Tex { .. })),
            "something was drawn over the alarm band"
        );
    }
    {
        let ids: Vec<TexId> = (0..Toast::all().len()).map(TexId::from_raw).collect();
        let alarm_tex = |h: &Hud| {
            let mut out = Vec::new();
            h.draw(Canvas::FRAMED, 0, &mut out);
            out.iter().find_map(|d| match d {
                Draw::Tex { tex, .. } => Some(*tex),
                _ => None,
            })
        };
        let mut h = Hud::new();
        h.set_toasts(ids.clone());
        h.set_alarm(true, 0);
        assert_eq!(alarm_tex(&h), Some(ids[Toast::CardUnwritable.index()]));
        h.set_alarm_toast(Toast::CardRepair);
        assert_eq!(alarm_tex(&h), Some(ids[Toast::CardRepair.index()]));
    }
}
