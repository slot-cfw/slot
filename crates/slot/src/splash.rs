use slot_gfx::{Canvas, Compositor, Draw};

pub fn logo_rect(panel: (u32, u32), logo: (u32, u32)) -> (f32, f32, f32, f32) {
    let canvas = Canvas::of(panel);
    let scale = panel.0 as f32 / canvas.w;
    let (w, h) = (
        (logo.0 as f32 * scale).round(),
        (logo.1 as f32 * scale).round(),
    );
    let x = ((panel.0 as f32 - w) / 2.0).floor();
    let y = ((panel.1 as f32 - h) / 2.0).floor();
    (x / scale, y / scale, w / scale, h / scale)
}

pub fn draw(compositor: &mut Compositor, panel: (u32, u32)) {
    let (logo, ground) = crate::frontend::bundled_logo();
    if logo.w == 0 {
        return;
    }
    let canvas = Canvas::of(panel);
    let tex = compositor.create_texture(logo.w, logo.h, &logo.rgba);
    let (x, y, w, h) = logo_rect(panel, (logo.w, logo.h));
    compositor.fit(panel);
    compositor.begin_frame();
    compositor.draw_list(&[
        Draw::Rect {
            x: 0.0,
            y: 0.0,
            w: canvas.w,
            h: canvas.h,
            colour: ground,
        },
        Draw::Tex {
            x,
            y,
            w,
            h,
            tex,
            alpha: 1.0,
        },
    ]);
    compositor.end_frame(panel);
}
