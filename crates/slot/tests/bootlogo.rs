use slot::bootlogo::{encode, install, pending, size, Bmp, Logo, Outcome};

const BG: [u8; 3] = [11, 14, 17];
const INK: [u8; 3] = [240, 240, 240];

fn mark() -> Bmp {
    let (width, height) = (5, 3);
    let mut rgb = vec![BG; width * height];
    rgb[width + 1] = INK;
    rgb[width + 3] = [200, 0, 0];
    Bmp { width, height, rgb }
}

fn word() -> Logo {
    Logo::Wordmark(encode(&mark()))
}

fn screen(w: usize, h: usize, fill: u8) -> Vec<u8> {
    encode(&Bmp {
        width: w,
        height: h,
        rgb: vec![[fill; 3]; w * h],
    })
}

#[test]
fn the_logo_takes_the_size_of_the_one_already_on_the_panel() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("bootlogo.bmp"), screen(64, 48, 1)).unwrap();
    assert_eq!(install(&word(), d.path()).unwrap(), Outcome::Installed);
    let logo = std::fs::read(d.path().join("bootlogo.bmp")).unwrap();
    assert_eq!(size(&logo), Some((64, 48)));
    assert_eq!(logo.len(), screen(64, 48, 1).len());
    assert_eq!(
        std::fs::read(d.path().join("bootlogo.baseos.bmp")).unwrap(),
        screen(64, 48, 1)
    );
    assert!(!d.path().join("bootlogo.tmp").exists());
    assert_eq!(install(&word(), d.path()).unwrap(), Outcome::Same);
}

#[test]
fn a_wrong_sized_logo_is_rebuilt_at_the_size_of_the_original() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("bootlogo.baseos.bmp"), screen(64, 48, 1)).unwrap();
    std::fs::write(d.path().join("bootlogo.bmp"), screen(72, 48, 2)).unwrap();
    assert_eq!(install(&word(), d.path()).unwrap(), Outcome::Installed);
    let logo = std::fs::read(d.path().join("bootlogo.bmp")).unwrap();
    assert_eq!(size(&logo), Some((64, 48)));
    assert_eq!(
        std::fs::read(d.path().join("bootlogo.baseos.bmp")).unwrap(),
        screen(64, 48, 1),
        "the original was overwritten"
    );
}

#[test]
fn a_bad_wordmark_or_no_logo_to_measure_never_touches_the_partition() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("bootlogo.bmp"), screen(64, 48, 1)).unwrap();
    assert_eq!(
        install(&Logo::Wordmark(encode(&mark())[..20].to_vec()), d.path()).unwrap(),
        Outcome::Invalid
    );
    assert_eq!(
        std::fs::read(d.path().join("bootlogo.bmp")).unwrap(),
        screen(64, 48, 1)
    );
    assert!(!d.path().join("bootlogo.baseos.bmp").exists());

    let empty = tempfile::tempdir().unwrap();
    assert_eq!(install(&word(), empty.path()).unwrap(), Outcome::Invalid);
    assert!(!empty.path().join("bootlogo.bmp").exists());
}

#[test]
fn a_config_logo_is_installed_byte_for_byte() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("bootlogo.bmp"), screen(64, 48, 1)).unwrap();
    let user = b"BM a 32-bit bitmap the bootloader can draw".to_vec();
    assert_eq!(
        install(&Logo::Exact(user.clone()), d.path()).unwrap(),
        Outcome::Installed
    );
    assert_eq!(std::fs::read(d.path().join("bootlogo.bmp")).unwrap(), user);
    assert_eq!(
        std::fs::read(d.path().join("bootlogo.baseos.bmp")).unwrap(),
        screen(64, 48, 1)
    );
    assert_eq!(pending(&Logo::Exact(user), d.path()), Some(Outcome::Same));
}
