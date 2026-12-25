use slot_ui::{
    draw_corners, draw_footer, wifi_face, Canvas, Draw, Gauge, Printed, TexId, UndoFace,
};

const WIFI: TexId = TexId::from_raw(2);

fn gauge(wifi: bool) -> Gauge {
    Gauge {
        battery: None,
        percent: Printed::new(TexId::from_raw(1), 50),
        wifi: wifi.then_some((WIFI, 18, 14)),
        alert: None,
    }
}

fn icon(out: &[Draw]) -> Option<(f32, f32, f32, f32)> {
    out.iter().find_map(|d| match d {
        Draw::Tex {
            x, y, w, h, tex, ..
        } if *tex == WIFI => Some((*x, *y, *x + *w, *y + *h)),
        _ => None,
    })
}

fn ink(f: &UndoFace) -> Vec<[u8; 3]> {
    f.rgba
        .chunks(4)
        .filter(|p| p[3] > 128)
        .map(|p| [p[0], p[1], p[2]])
        .collect()
}

const ROW_W: f32 = 14.0 + 5.0 + 26.4 + 3.0 + 7.0 + 50.0;

#[test]
fn it_sits_right_of_the_percent_in_the_footer() {
    let mut out = Vec::new();
    let clock = Printed::default();
    draw_footer(Canvas::FRAMED, gauge(true), None, clock, [255; 3], &mut out);
    let (left, top, _, bottom) = icon(&out).unwrap();
    assert!(left > 24.0 + ROW_W, "{left}");
    assert!(top > 422.0 && bottom < 480.0, "{top}..{bottom}");
}

#[test]
fn it_sits_right_of_the_percent_at_the_top() {
    let mut out = Vec::new();
    draw_corners(
        Canvas::FRAMED,
        gauge(true),
        None,
        Printed::default(),
        &mut out,
    );
    let (left, top, _, bottom) = icon(&out).unwrap();
    assert!(left > 16.0 + ROW_W && left < 16.0 + ROW_W + 20.0, "{left}");
    assert!(top > 0.0 && bottom < 40.0, "{top}..{bottom}");
}

#[test]
fn no_bar_shows_it_while_wifi_is_down() {
    let mut out = Vec::new();
    let clock = Printed::default();
    draw_corners(Canvas::FRAMED, gauge(false), None, clock, &mut out);
    draw_footer(
        Canvas::FRAMED,
        gauge(false),
        None,
        clock,
        [255; 3],
        &mut out,
    );
    assert_eq!(icon(&out), None);
}

#[test]
fn it_wears_the_footer_ink() {
    let face = wifi_face(3, [10, 20, 30]);
    let inked = ink(&face);
    assert!(inked.len() > 30, "{}", inked.len());
    assert!(inked.iter().all(|c| *c == [10, 20, 30]));
}

#[test]
fn a_stronger_signal_fills_more_of_the_fan_in_the_same_box() {
    let faces: Vec<UndoFace> = (1..=3).map(|n| wifi_face(n, [255; 3])).collect();
    let fills: Vec<usize> = faces.iter().map(|f| ink(f).len()).collect();
    assert!(fills.windows(2).all(|w| w[1] > w[0]), "{fills:?}");
    assert!(faces.iter().all(|f| (f.w, f.h) == (faces[0].w, faces[0].h)));
    assert!(faces[0].h <= 16, "{}", faces[0].h);
}
