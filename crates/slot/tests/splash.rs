use slot::bootlogo::decode;
use slot::splash::logo_rect;

const PANEL: (u32, u32) = (960, 640);
const ICON: u32 = 432;

#[test]
fn slots_splash_lands_on_the_pixels_of_androids() {
    let bmp = decode(include_bytes!("../../../card/System/bootlogo.bmp")).unwrap();
    let (x, y, w, h) = logo_rect(PANEL, (bmp.width as u32, bmp.height as u32));
    let scale = PANEL.0 as f32 / 720.0;
    let panel = [x, y, w, h].map(|v| (v * scale).round() as u32);
    assert_eq!(panel, [349, 270, 261, 100]);

    let mut reader = png::Decoder::new(
        &include_bytes!("../../../android/res/drawable-hdpi/splash_logo.png")[..],
    )
    .read_info()
    .unwrap();
    let mut icon = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut icon).unwrap();
    assert_eq!((info.width, info.height), (ICON, ICON));
    assert_eq!(info.color_type, png::ColorType::Rgb);
    let lit: Vec<(u32, u32)> = icon
        .chunks_exact(3)
        .zip(0..)
        .filter(|(p, _)| *p != &icon[..3])
        .map(|(_, i)| (i % ICON, i / ICON))
        .map(|(x, y)| (x + (PANEL.0 - ICON) / 2, y + (PANEL.1 - ICON) / 2))
        .collect();
    for (x, y) in &lit {
        assert!((panel[0]..panel[0] + panel[2]).contains(x), "{x}");
        assert!((panel[1]..panel[1] + panel[3]).contains(y), "{y}");
    }
    assert!(!lit.is_empty());
}
