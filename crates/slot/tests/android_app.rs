mod common;

use common::{app_playing_in, tmp_root_with_carts};
use slot::app::{App, Phase, ANDROID_HIDDEN};
use slot_input::Action;
use slot_store::{read_slot_state, Core, Platform, StateRing, Zone};

#[test]
fn android_hides_the_rows_it_cannot_serve() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.set_on_android(true);
    let hidden = a.hidden_rows();
    for row in ANDROID_HIDDEN {
        assert!(hidden.contains(&row), "{row:?} still shows");
    }
}

#[test]
fn android_shows_general_controls_tools_and_about() {
    use slot_ui::QuickRow;
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = App::boot(d.path());
    a.set_on_android(true);
    let hidden = a.hidden_rows();
    assert_eq!(
        QuickRow::General.shown(&hidden),
        [
            QuickRow::General,
            QuickRow::Controls,
            QuickRow::Network,
            QuickRow::About
        ]
    );
    assert_eq!(
        QuickRow::Server.shown(&hidden),
        [QuickRow::Server, QuickRow::FetchArt]
    );
}

#[test]
fn the_handhelds_still_show_them() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let a = app_playing_in(d.path(), "Emerald");
    let hidden = a.hidden_rows();
    for row in ANDROID_HIDDEN {
        assert!(!hidden.contains(&row), "{row:?} is hidden on a handheld");
    }
}

#[test]
fn a_doze_on_android_never_powers_off() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.set_on_android(true);
    a.apply(Action::LidClose);
    assert!(matches!(a.phase(), Phase::Doze { .. }));
    a.on_doze_timeout();
    assert!(!a.powering_off(), "the doze timed out into a power off");
    assert!(
        StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
            .read_resume()
            .unwrap()
            .is_some(),
        "closing the lid did not make the game durable"
    );
}

#[test]
fn android_takes_the_system_clock_instead_of_asking() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = App::boot(d.path());
    assert!(matches!(a.phase(), Phase::SetClock { .. }));
    a.use_system_clock(Zone::parse("America/New_York"));
    assert!(!matches!(a.phase(), Phase::SetClock { .. }));
    let state = read_slot_state(d.path());
    assert!(state.clock_set);
    assert_eq!(state.zone, Zone::parse("America/New_York").unwrap());
}

#[test]
fn an_unknown_system_zone_keeps_the_saved_one() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = App::boot(d.path());
    let before = read_slot_state(d.path()).zone;
    a.use_system_clock(None);
    assert!(!matches!(a.phase(), Phase::SetClock { .. }));
    assert_eq!(read_slot_state(d.path()).zone, before);
}

fn lock_and_unlock(a: &mut App) {
    a.apply(Action::LidClose);
    for _ in 0..120 {
        a.update(1.0 / 60.0);
    }
    a.apply(Action::LidOpen);
}

#[test]
fn locking_in_a_menu_comes_back_to_the_same_row() {
    let (_d, mut a) = on_the_shelf();
    a.apply(Action::QuickMenu);
    press(&mut a, slot_input::Btn::Down);
    let row = a.quick_menu();
    assert!(row.is_some());
    lock_and_unlock(&mut a);
    assert_eq!(a.quick_menu(), row);
}

#[test]
fn locking_in_the_core_picker_leaves_it_open() {
    let (_d, mut a) = on_the_shelf();
    a.apply(Action::GbaDown(slot_input::Btn::Start));
    assert!(a.core_picker().is_some());
    lock_and_unlock(&mut a);
    assert!(a.core_picker().is_some());
}

#[test]
fn a_game_that_seats_while_locked_waits_for_the_unlock() {
    let (_d, mut a) = on_the_shelf();
    a.apply(Action::Insert);
    assert!(matches!(a.phase(), Phase::Inserting { .. }));
    a.apply(Action::LidClose);
    a.on_core_ready();
    for _ in 0..120 {
        a.update(1.0 / 60.0);
    }
    assert!(matches!(a.phase(), Phase::Doze { .. }), "{:?}", a.phase());
    a.apply(Action::LidOpen);
    assert!(
        matches!(a.phase(), Phase::Playing { .. }),
        "{:?}",
        a.phase()
    );
}

struct Volumes(
    std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    slot_power::SimPlatform,
    std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
);

impl slot_power::Platform for Volumes {
    fn set_backlight(&mut self, step: u8) {
        self.1.set_backlight(step);
    }
    fn battery(&self) -> Option<slot_power::Battery> {
        self.1.battery()
    }
    fn charge(&self) -> slot_power::Charge {
        self.1.charge()
    }
    fn set_led(&mut self, state: slot_power::LedState) {
        self.1.set_led(state);
    }
    fn poweroff(&mut self) -> ! {
        self.1.poweroff()
    }
    fn restart(&mut self) -> ! {
        self.1.restart()
    }
    fn root(&self) -> &std::path::Path {
        self.1.root()
    }
    fn now(&self) -> i64 {
        self.1.now()
    }
    fn set_clock(&mut self, secs: i64) {
        self.1.set_clock(secs);
    }
    fn set_rumble(&mut self, strength: u16) {
        self.1.set_rumble(strength);
    }
    fn set_volume(&mut self, percent: u8) {
        self.0.lock().unwrap().push(percent);
    }
    fn set_system_brightness(&mut self, step: u8) {
        self.2.lock().unwrap().push(step);
    }
}

fn android_with_volumes() -> (
    tempfile::TempDir,
    slot::app::App,
    std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
) {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    let set = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    a.set_power(slot_power::Power::new(
        Box::new(Volumes(
            set.clone(),
            slot_power::SimPlatform::at(d.path().to_path_buf()),
            Default::default(),
        )),
        std::time::Duration::from_secs(60),
    ));
    a.set_on_android(true);
    (d, a, set)
}

fn with_brightness(
    android: bool,
) -> (
    tempfile::TempDir,
    slot::app::App,
    std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
) {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    let set = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    a.set_on_android(android);
    a.set_power(slot_power::Power::new(
        Box::new(Volumes(
            Default::default(),
            slot_power::SimPlatform::at(d.path().to_path_buf()),
            set.clone(),
        )),
        std::time::Duration::from_secs(60),
    ));
    (d, a, set)
}

#[test]
fn the_brightness_shortcut_sets_androids_brightness() {
    let (_d, mut a, set) = with_brightness(true);
    let before = a.brightness();
    a.apply(Action::BrightnessUp);
    assert_eq!(a.brightness(), before + 1);
    assert_eq!(*set.lock().unwrap(), [before + 2]);
}

#[test]
fn only_a_brightness_press_writes_androids_brightness() {
    let (_d, mut a, set) = with_brightness(true);
    a.adopt_system_brightness(200);
    a.apply(Action::LidClose);
    a.apply(Action::LidOpen);
    assert!(set.lock().unwrap().is_empty(), "{:?}", set.lock().unwrap());
}

#[test]
fn androids_brightness_fills_the_bar_and_lifts_the_dimming() {
    let (_d, mut a, _set) = with_brightness(true);
    for _ in 0..30 {
        a.apply(Action::BrightnessDown);
    }
    assert_eq!((a.brightness(), a.brightness_level()), (0, 0));
    a.adopt_system_brightness(8);
    assert_eq!(a.brightness_level(), 0, "the lowest step lost its dimming");
    a.adopt_system_brightness(255);
    assert_eq!((a.brightness(), a.dim()), (9, 0));
}

#[test]
fn the_handhelds_do_not_set_a_system_brightness() {
    let (_d, mut a, set) = with_brightness(false);
    a.apply(Action::BrightnessUp);
    assert!(set.lock().unwrap().is_empty());
}

#[test]
fn android_shows_the_brightness_rows() {
    let (_d, a, _set) = with_brightness(true);
    let hidden = a.hidden_rows();
    assert!(!hidden.contains(&slot_ui::QuickRow::Brightness));
    assert!(!hidden.contains(&slot_ui::QuickRow::PlayBrightness));
}

#[test]
fn android_plays_its_samples_at_full_level() {
    let (_d, a, _) = android_with_volumes();
    assert!(a.volume() < 100);
    assert_eq!(a.applied_volume(), 100);
}

#[test]
fn the_bar_sets_the_system_volume() {
    let (_d, mut a, set) = android_with_volumes();
    let before = a.volume();
    a.apply(Action::VolumeUp);
    let after = a.volume();
    assert!(after > before);
    assert_eq!(set.lock().unwrap().last(), Some(&after));
    assert_eq!(a.applied_volume(), 100);
}

#[test]
fn the_system_volume_fills_the_bar() {
    let (_d, mut a, set) = android_with_volumes();
    a.adopt_system_volume(20);
    assert_eq!(a.volume(), 20);
    assert!(
        set.lock().unwrap().is_empty(),
        "adopting the volume wrote it back"
    );
}

#[test]
fn the_handhelds_scale_their_own_samples() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let a = app_playing_in(d.path(), "Emerald");
    assert!(a.output_volume() < 100);
    assert_eq!(a.applied_volume(), a.output_volume());
}

struct Net(Option<bool>, slot_power::SimPlatform);

impl slot_power::Platform for Net {
    fn set_backlight(&mut self, step: u8) {
        self.1.set_backlight(step);
    }
    fn battery(&self) -> Option<slot_power::Battery> {
        self.1.battery()
    }
    fn charge(&self) -> slot_power::Charge {
        self.1.charge()
    }
    fn set_led(&mut self, state: slot_power::LedState) {
        self.1.set_led(state);
    }
    fn poweroff(&mut self) -> ! {
        self.1.poweroff()
    }
    fn restart(&mut self) -> ! {
        self.1.restart()
    }
    fn root(&self) -> &std::path::Path {
        self.1.root()
    }
    fn now(&self) -> i64 {
        self.1.now()
    }
    fn set_clock(&mut self, secs: i64) {
        self.1.set_clock(secs);
    }
    fn set_rumble(&mut self, strength: u16) {
        self.1.set_rumble(strength);
    }
    fn online(&self) -> Option<bool> {
        self.0
    }
}

fn with_net(online: Option<bool>) -> (tempfile::TempDir, slot::app::App) {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.set_power(slot_power::Power::new(
        Box::new(Net(
            online,
            slot_power::SimPlatform::at(d.path().to_path_buf()),
        )),
        std::time::Duration::from_secs(60),
    ));
    a.set_wifi(slot::wifi::Wifi::inline(Box::new(slot::wifi::Fake::new(
        vec![],
        &[],
    ))));
    (d, a)
}

#[test]
fn the_platform_says_when_it_is_online() {
    let (_d, a) = with_net(Some(true));
    assert!(a.wifi_up());
    let (_d, a) = with_net(Some(false));
    assert!(!a.wifi_up());
}

#[test]
fn a_platform_without_a_view_leaves_it_to_slots_own_wifi() {
    let (_d, a) = with_net(None);
    assert!(!a.wifi_up());
}

#[test]
fn every_row_that_opens_a_page_on_android_has_rows_behind_it() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = App::boot(d.path());
    a.set_on_android(true);
    let hidden = a.hidden_rows();
    for row in slot_ui::QuickRow::ALL {
        if hidden.contains(&row) {
            continue;
        }
        if let Some(first) = row.child() {
            assert!(
                !first.shown(&hidden).is_empty(),
                "{row:?} shows on Android and opens an empty page"
            );
        }
    }
}

#[test]
fn the_receipt_is_built_at_the_panels_own_pixels() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = App::boot(d.path());
    a.set_panel((720, 480));
    assert_eq!(a.paper_scale(), 1.0);
    a.set_panel((960, 640));
    assert_eq!(a.paper_scale(), 4.0 / 3.0);
}

#[cfg(target_os = "macos")]
fn render_konkr(android: bool, about: bool) -> Option<Vec<u8>> {
    use slot_gfx::{Compositor, HeadlessSurface};
    let panel = (960, 640);
    let surface = HeadlessSurface::new().ok()?;
    let mut c = Compositor::new(&surface).ok()?;
    let d = tmp_root_with_carts(&["Emerald", "Zzz"]);
    common::clocked(d.path());
    common::plain_wallpaper(d.path());
    let mut f = slot::frontend::Frontend::boot(Box::new(
        slot_power::SimPlatform::at(d.path().to_path_buf()).stopped_at(1_793_000_000),
    ));
    f.app_mut().set_on_android(android);
    c.fit(panel);
    f.upload_faces(&mut c);
    f.upload_bezel(&mut c, panel);
    let a = f.app_mut();
    for _ in 0..300 {
        a.update(1.0 / 60.0);
    }
    if about {
        a.apply(Action::QuickMenu);
        common::reach(
            a,
            slot_ui::QuickRow::About,
            |a: &App| a.quick_menu(),
            |a: &mut App| {
                a.apply(Action::GbaDown(slot_input::Btn::Down));
                a.apply(Action::GbaUp(slot_input::Btn::Down));
            },
        );
        a.apply(Action::GbaDown(slot_input::Btn::A));
        a.apply(Action::GbaUp(slot_input::Btn::A));
        assert!(matches!(a.phase(), Phase::About), "{:?}", a.phase());
    }
    for _ in 0..60 {
        f.app_mut().update(1.0 / 60.0);
        f.compose(&mut c);
    }
    let frame = c.read_window(panel);
    if let Ok(dir) = std::env::var("SCRATCH_PNG_DIR") {
        let name = match (android, about) {
            (true, true) => "konkr-about",
            (false, true) => "handheld-about-960x640",
            (_, false) => "konkr-shelf",
        };
        let file = std::fs::File::create(format!("{dir}/{name}.png")).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(file), panel.0, panel.1);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&frame).unwrap();
    }
    Some(frame)
}

#[cfg(target_os = "macos")]
#[test]
fn the_konkr_about_screen_wears_its_own_plate() {
    let Some(konkr) = render_konkr(true, true) else {
        return;
    };
    let Some(handheld) = render_konkr(false, true) else {
        return;
    };
    assert!(
        konkr != handheld,
        "the About screen on Android is the AGS-102 plate"
    );
    let Some(shelf) = render_konkr(true, false) else {
        return;
    };
    assert!(shelf.iter().any(|&b| b != 0));
}

struct Shelf {
    apps: Vec<slot::apps::Launchable>,
    launched: std::sync::Arc<std::sync::Mutex<Vec<slot::apps::Launchable>>>,
}

impl slot::apps::Launcher for Shelf {
    fn own_package(&self) -> String {
        "cfw.slot".to_string()
    }
    fn installed(&self) -> Vec<slot::apps::Launchable> {
        self.apps.clone()
    }
    fn launch(&self, app: &slot::apps::Launchable) {
        self.launched.lock().unwrap().push(app.clone());
    }
}

fn launchable(label: &str, package: &str) -> slot::apps::Launchable {
    slot::apps::Launchable {
        label: label.to_string(),
        package: package.to_string(),
        activity: format!("{package}.Main"),
    }
}

type Launched = std::sync::Arc<std::sync::Mutex<Vec<slot::apps::Launchable>>>;

fn on_the_shelf() -> (tempfile::TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    slot_store::write_slot_state(
        d.path(),
        &slot_store::SlotState {
            clock_set: true,
            ..Default::default()
        },
    )
    .unwrap();
    let (mut a, _) = common::app_booting_at(d.path(), common::CLOCK_IS_SET);
    assert!(matches!(a.phase(), Phase::Shelf), "{:?}", a.phase());
    a.set_on_android(true);
    (d, a)
}

fn android_with_apps(labels: &[(&str, &str)]) -> (tempfile::TempDir, App, Launched) {
    let (d, mut a) = on_the_shelf();
    let launched = Launched::default();
    a.set_launcher(std::sync::Arc::new(Shelf {
        apps: labels.iter().map(|(l, p)| launchable(l, p)).collect(),
        launched: launched.clone(),
    }));
    (d, a, launched)
}

fn press(a: &mut App, btn: slot_input::Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

fn open_apps(a: &mut App) {
    a.apply(Action::QuickMenu);
    common::reach(
        a,
        slot_ui::QuickRow::Apps,
        |a: &App| a.quick_menu(),
        |a: &mut App| press(a, slot_input::Btn::Down),
    );
    press(a, slot_input::Btn::A);
    assert!(matches!(a.phase(), Phase::Apps { .. }), "{:?}", a.phase());
    let began = std::time::Instant::now();
    while a.network_screen().unwrap().lines.is_empty() && began.elapsed().as_secs() < 5 {
        a.tick_ms(a.now() + 1);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn shown_labels(a: &App) -> Vec<String> {
    a.network_screen()
        .unwrap()
        .lines
        .into_iter()
        .map(|l| l.label)
        .collect()
}

#[test]
fn android_puts_apps_between_tools_and_about() {
    use slot_ui::QuickRow;
    let (_d, a, _) = android_with_apps(&[]);
    assert_eq!(
        QuickRow::General.shown(&a.hidden_rows()),
        [
            QuickRow::General,
            QuickRow::Controls,
            QuickRow::Network,
            QuickRow::Apps,
            QuickRow::About
        ]
    );
}

#[test]
fn the_handhelds_have_no_apps_page() {
    let (_d, mut a, _) = android_with_apps(&[]);
    a.set_on_android(false);
    assert!(a.hidden_rows().contains(&slot_ui::QuickRow::Apps));
}

#[test]
fn apps_list_every_app_by_name() {
    let (_d, mut a, _) = android_with_apps(&[
        ("YouTube", "com.google.android.youtube"),
        ("slot.", "cfw.slot"),
        ("chrome", "com.android.chrome"),
        ("Files", "com.android.documentsui"),
    ]);
    open_apps(&mut a);
    assert_eq!(shown_labels(&a), ["chrome", "Files", "YouTube"]);
    assert_eq!(a.network_action(), Some("Open"));
}

#[test]
fn a_launches_the_picked_app() {
    let (_d, mut a, launched) = android_with_apps(&[
        ("Files", "com.android.documentsui"),
        ("Chrome", "com.android.chrome"),
    ]);
    open_apps(&mut a);
    press(&mut a, slot_input::Btn::Down);
    press(&mut a, slot_input::Btn::A);
    assert_eq!(
        *launched.lock().unwrap(),
        [launchable("Files", "com.android.documentsui")]
    );
}

#[test]
fn b_backs_out_of_apps() {
    let (_d, mut a, _) = android_with_apps(&[("Files", "com.android.documentsui")]);
    open_apps(&mut a);
    press(&mut a, slot_input::Btn::B);
    assert_eq!(a.quick_menu(), Some(slot_ui::QuickRow::Apps));
}

#[test]
fn a_long_app_list_scrolls_to_the_pick() {
    let names: Vec<(String, String)> = (0..40)
        .map(|i| (format!("App {i:02}"), format!("com.example.app{i:02}")))
        .collect();
    let apps: Vec<(&str, &str)> = names.iter().map(|(l, p)| (&l[..], &p[..])).collect();
    let (_d, mut a, _) = android_with_apps(&apps);
    open_apps(&mut a);
    for _ in 0..35 {
        press(&mut a, slot_input::Btn::Down);
    }
    let screen = a.network_screen().unwrap();
    assert_eq!(screen.selected, 35);
    let (start, len) = slot_ui::net_window(a.canvas(), screen.lines.len(), 35);
    assert!(len < screen.lines.len(), "forty apps fit on one page");
    assert!((start..start + len).contains(&35));
    press(&mut a, slot_input::Btn::Up);
    assert_eq!(a.network_screen().unwrap().selected, 34);
}

fn three_apps() -> (tempfile::TempDir, App, Launched) {
    let (d, mut a, launched) = android_with_apps(&[
        ("Chrome", "c.chrome"),
        ("Files", "c.files"),
        ("Maps", "c.maps"),
    ]);
    open_apps(&mut a);
    (d, a, launched)
}

fn checks(a: &App) -> Vec<Option<bool>> {
    let lines = a.network_screen().unwrap().lines;
    lines.into_iter().map(|l| l.check).collect()
}

#[test]
fn select_shows_every_app_with_a_checkbox_and_hides_the_unchecked() {
    use slot_input::Btn;
    let (_d, mut a, launched) = three_apps();
    assert_eq!(checks(&a), [None; 3]);
    press(&mut a, Btn::Select);
    assert_eq!(checks(&a), [Some(true); 3]);
    press(&mut a, Btn::Down);
    assert_eq!(a.network_action(), Some("Hide"));
    press(&mut a, Btn::A);
    assert_eq!(a.network_action(), Some("Show"));
    assert_eq!(checks(&a), [Some(true), Some(false), Some(true)]);
    assert!(
        launched.lock().unwrap().is_empty(),
        "a check opened the app"
    );
    press(&mut a, Btn::Select);
    assert_eq!(shown_labels(&a), ["Chrome", "Maps"]);
    assert_eq!(checks(&a), [None; 2]);
    press(&mut a, Btn::A);
    assert_eq!(*launched.lock().unwrap(), [launchable("Maps", "c.maps")]);
    press(&mut a, Btn::Select);
    assert_eq!(shown_labels(&a), ["Chrome", "Files", "Maps"]);
    assert_eq!(a.network_screen().unwrap().selected, 2);
    press(&mut a, Btn::Up);
    press(&mut a, Btn::A);
    press(&mut a, Btn::B);
    assert_eq!(shown_labels(&a), ["Chrome", "Files", "Maps"]);
    assert_eq!(a.network_screen().unwrap().selected, 1);
}

#[test]
fn hidden_apps_stay_hidden_and_a_new_app_shows() {
    use slot_input::Btn;
    let (_d, mut a, launched) = three_apps();
    press(&mut a, Btn::Select);
    press(&mut a, Btn::A);
    press(&mut a, Btn::Select);
    press(&mut a, Btn::B);
    assert_eq!(a.quick_menu(), Some(slot_ui::QuickRow::Apps));
    press(&mut a, Btn::B);
    let mut b = App::boot(_d.path());
    b.use_system_clock(None);
    b.set_on_android(true);
    b.set_launcher(std::sync::Arc::new(Shelf {
        apps: [
            ("Chrome", "c.chrome"),
            ("Files", "c.files"),
            ("New", "c.new"),
        ]
        .map(|(l, p)| launchable(l, p))
        .to_vec(),
        launched,
    }));
    open_apps(&mut b);
    assert_eq!(shown_labels(&b), ["Files", "New"]);
}

#[test]
fn hiding_every_app_says_how_to_get_them_back() {
    use slot_input::Btn;
    let (_d, mut a, launched) = three_apps();
    press(&mut a, Btn::Select);
    for _ in 0..3 {
        press(&mut a, Btn::A);
        press(&mut a, Btn::Down);
    }
    press(&mut a, Btn::Select);
    let screen = a.network_screen().unwrap();
    assert!(screen.lines.is_empty());
    assert_eq!(screen.message, Some(slot::apps::NONE_SHOWN));
    assert_eq!(a.network_action(), None);
    for btn in [Btn::Up, Btn::Down, Btn::A] {
        press(&mut a, btn);
    }
    assert!(launched.lock().unwrap().is_empty());
    press(&mut a, Btn::Select);
    assert_eq!(checks(&a), [Some(false); 3]);
}

#[test]
fn holding_down_keeps_scrolling_the_apps() {
    let names: Vec<(String, String)> = (0..40)
        .map(|i| (format!("App {i:02}"), format!("com.example.app{i:02}")))
        .collect();
    let apps: Vec<(&str, &str)> = names.iter().map(|(l, p)| (&l[..], &p[..])).collect();
    let (_d, mut a, _) = android_with_apps(&apps);
    open_apps(&mut a);
    let at = |a: &App| a.network_screen().unwrap().selected;
    let run = |a: &mut App| {
        for _ in 0..60 {
            a.tick_ms(a.now() + 16);
        }
    };
    a.apply(Action::GbaDown(slot_input::Btn::Down));
    assert_eq!(at(&a), 1);
    run(&mut a);
    let held = at(&a);
    assert!(held > 3, "a held down only reached {held}");
    a.apply(Action::GbaUp(slot_input::Btn::Down));
    run(&mut a);
    assert_eq!(at(&a), held, "it kept scrolling after the release");
    a.apply(Action::GbaDown(slot_input::Btn::Up));
    run(&mut a);
    assert!(at(&a) < held - 1, "a held up did not repeat");
}

fn settle(a: &mut App, ms: u128, until: impl Fn(&App) -> bool) -> bool {
    let began = std::time::Instant::now();
    while began.elapsed().as_millis() < ms {
        a.tick_ms(a.now() + 1);
        if until(a) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    false
}

fn has(a: &App, stem: &str) -> bool {
    a.carts().any(|c| c.stem == stem)
}

#[test]
fn coming_back_finds_games_copied_while_away() {
    let (d, mut a) = on_the_shelf();
    std::fs::write(d.path().join("Games/GBA/Minish.gba"), [0u8; 64]).unwrap();
    assert!(
        !settle(&mut a, 300, |a| has(a, "Minish")),
        "found before coming back"
    );
    a.rescan_library();
    assert!(
        settle(&mut a, 5000, |a| has(a, "Minish")),
        "Minish never appeared"
    );
    assert!(has(&a, "Emerald"));
}

#[test]
fn a_game_in_play_holds_the_rescan() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.set_on_android(true);
    std::fs::write(d.path().join("Games/GBA/Minish.gba"), [0u8; 64]).unwrap();
    a.rescan_library();
    assert!(!settle(&mut a, 300, |a| has(a, "Minish")));
    assert!(matches!(a.phase(), Phase::Playing { .. }));
}

#[cfg(target_os = "macos")]
fn save_png(name: &str, panel: (u32, u32), frame: &[u8]) {
    let Ok(dir) = std::env::var("SCRATCH_PNG_DIR") else {
        return;
    };
    let file = std::fs::File::create(format!("{dir}/{name}.png")).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(file), panel.0, panel.1);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(frame).unwrap();
}

#[cfg(target_os = "macos")]
fn render_apps(count: usize, down: usize, choosing: bool, hide: usize) -> Option<Vec<u8>> {
    use slot_gfx::{Compositor, HeadlessSurface};
    let panel = (960, 640);
    let surface = HeadlessSurface::new().ok()?;
    let mut c = Compositor::new(&surface).ok()?;
    let d = tmp_root_with_carts(&["Emerald", "Zzz"]);
    common::clocked(d.path());
    common::plain_wallpaper(d.path());
    let mut f = slot::frontend::Frontend::boot(Box::new(
        slot_power::SimPlatform::at(d.path().to_path_buf()).stopped_at(1_793_000_000),
    ));
    f.app_mut().set_on_android(true);
    let names = [
        "Files",
        "Chrome",
        "YouTube",
        "Camera",
        "Gallery",
        "Clock",
        "Calculator",
        "Contacts",
        "Play Store",
        "Music",
        "RetroArch",
        "Gmail",
        "Maps",
        "Photos",
        "Calendar",
        "Drive",
    ];
    f.app_mut().set_launcher(std::sync::Arc::new(Shelf {
        apps: names
            .iter()
            .take(count)
            .map(|n| launchable(n, &format!("com.example.{}", n.to_lowercase())))
            .collect(),
        launched: Launched::default(),
    }));
    c.fit(panel);
    f.upload_faces(&mut c);
    f.upload_bezel(&mut c, panel);
    for _ in 0..300 {
        f.app_mut().update(1.0 / 60.0);
    }
    open_apps(f.app_mut());
    if choosing || hide > 0 {
        press(f.app_mut(), slot_input::Btn::Select);
    }
    for _ in 0..hide {
        press(f.app_mut(), slot_input::Btn::A);
        press(f.app_mut(), slot_input::Btn::Down);
    }
    if !choosing && hide > 0 {
        press(f.app_mut(), slot_input::Btn::Select);
    }
    for _ in 0..down {
        press(f.app_mut(), slot_input::Btn::Down);
    }
    for _ in 0..60 {
        f.app_mut().update(1.0 / 60.0);
        f.compose(&mut c);
    }
    let frame = c.read_window(panel);
    save_png(
        &format!("apps-{count}-{down}-{choosing}-{hide}"),
        panel,
        &frame,
    );
    Some(frame)
}

#[cfg(target_os = "macos")]
#[test]
fn the_apps_page_draws_its_rows() {
    let Some(short) = render_apps(4, 1, false, 0) else {
        return;
    };
    let Some(long) = render_apps(16, 12, false, 0) else {
        return;
    };
    assert!(short.iter().any(|&b| b != 0));
    assert!(short != long, "the long list drew the short one");
    let choosing = render_apps(8, 1, true, 2).unwrap();
    let none = render_apps(4, 0, false, 4).unwrap();
    assert!(choosing != none, "the checkbox list drew the empty one");
}

#[cfg(target_os = "macos")]
#[test]
fn the_file_access_screen_asks_with_a() {
    use slot_gfx::{Compositor, HeadlessSurface};
    let Ok(surface) = HeadlessSurface::new() else {
        return;
    };
    let Ok(mut c) = Compositor::new(&surface) else {
        return;
    };
    let panel = (960, 640);
    let faces = slot::file_access::upload(&mut c);
    slot::file_access::draw_access(&mut c, panel, faces);
    let px = c.read_window(panel);
    save_png("file-access", panel, &px);
    let lit = |y0: usize, y1: usize, x0: usize| {
        (y0..y1).any(|y| (x0..panel.0 as usize).any(|x| px[(y * panel.0 as usize + x) * 4] > 100))
    };
    assert!(lit(260, 380, 0), "no message in the middle of the panel");
    assert!(lit(560, 640, 700), "no A legend in the bottom right");
    assert!(!lit(0, 40, 0), "the top of the panel is not blank");
}
