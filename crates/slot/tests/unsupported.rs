use slot::unsupported::supported_panel;

#[test]
fn slot_starts_on_supported_panels_and_refuses_the_rest() {
    for (panel, supported) in [
        ((720, 480), true),
        ((640, 480), true),
        ((720, 720), true),
        ((960, 640), cfg!(feature = "android")),
        ((1024, 768), cfg!(feature = "nds")),
        ((480, 640), false),
        ((1280, 720), false),
        ((1280, 960), false),
    ] {
        assert_eq!(supported_panel(panel), supported, "{panel:?}");
    }
}
