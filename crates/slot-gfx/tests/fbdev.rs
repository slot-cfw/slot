use slot_gfx::panel_mode;

#[test]
fn the_visible_mode_is_read_rather_than_the_virtual_framebuffer() {
    assert_eq!(panel_mode("U:720x480p-59\n"), Some((720, 480)));
    assert_eq!(panel_mode("D:640x480i-60"), Some((640, 480)));
    assert_eq!(
        panel_mode("U:720x480p-59\nU:640x480p-60\n"),
        Some((720, 480))
    );
    assert_eq!(panel_mode("720x480p-59"), Some((720, 480)));
}
