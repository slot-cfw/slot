use qrcode::{EcLevel, QrCode, Version};
use slot_ui::{receipt_face, ReceiptText};

const URL: &str = "http://192.168.1.42/?pin=4821";

fn modules(url: &str) -> Vec<Vec<bool>> {
    let code = QrCode::with_version(url.as_bytes(), Version::Normal(3), EcLevel::M).unwrap();
    let w = code.width();
    code.to_colors()
        .chunks(w)
        .map(|r| r.iter().map(|c| *c == qrcode::Color::Dark).collect())
        .collect()
}

fn text(host: Option<&str>, ip: &str) -> ReceiptText {
    ReceiptText {
        host: host.map(str::to_string),
        ip: ip.to_string(),
        pin: "4821".to_string(),
    }
}

#[test]
fn qr_decodes_from_the_face() {
    let f = receipt_face(&modules(URL), &text(Some("GAMEBIT.LOCAL"), "192.168.1.42"));
    let mut img =
        rqrr::PreparedImage::prepare_from_greyscale(f.w as usize, f.h as usize, |x, y| {
            let i = (y * f.w as usize + x) * 4;
            let a = f.rgba[i + 3] as u32;
            let g = (f.rgba[i] as u32 * 30 + f.rgba[i + 1] as u32 * 59 + f.rgba[i + 2] as u32 * 11)
                / 100;
            ((g * a + 255 * (255 - a)) / 255) as u8
        });
    let grids = img.detect_grids();
    assert_eq!(grids.len(), 1);
    let (_, content) = grids[0].decode().unwrap();
    assert_eq!(content, URL);
}
