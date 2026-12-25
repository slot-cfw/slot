use std::sync::mpsc::channel;

use serde_json::json;
use slot::romm::grout::{options, Lib, LIB_ENV};
use slot::romm::Engine;

#[test]
fn the_real_library_opens_with_slots_definition() {
    let Some(path) = std::env::var_os(LIB_ENV) else {
        eprintln!("skipped: set {LIB_ENV} to a built libgrout");
        return;
    };
    let card = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(card.path().join("Games/GBA")).unwrap();
    std::fs::write(card.path().join("Games/GBA/Emerald.gba"), b"rom").unwrap();
    let data = card.path().join(slot::romm::grout::DATA_DIR);
    std::fs::create_dir_all(&data).unwrap();
    let (tx, _rx) = channel();
    let lib = Lib::open(std::path::Path::new(&path), &options(card.path()), tx).unwrap();

    let host = json!({ "root_uri": "http://127.0.0.1:9", "insecure_skip_verify": false });
    lib.call(1, "settings.set_host", &host).unwrap();
    lib.call(
        2,
        "settings.update",
        &json!({ "download_art": false, "api_timeout": 10 }),
    )
    .unwrap();
    let mapping = json!({ "fs_slug": "gba", "slug": "gba", "relative_path": "", "enabled": true });
    lib.call(3, "settings.set_directory_mapping", &mapping)
        .unwrap();
    let settings = lib.call(4, "settings.get", &json!({})).unwrap();
    assert_eq!(settings["hosts"][0]["root_uri"], "http://127.0.0.1:9");
    assert_eq!(settings["hosts"][0]["has_token"], false);

    let rom = card.path().join("Games/GBA/Emerald.gba");
    let rom = rom.to_string_lossy();
    let sync = json!({
        "rom_path": rom,
        "phase": "pre",
        "source": "launch",
        "games": { rom.as_ref(): { "emulator": "slot", "core": "mgba" } },
    });
    let refused = lib.call(6, "sync.run", &sync).unwrap_err();
    assert!(refused.is("not_configured"), "{refused}");
    let watch = lib
        .call(7, "installs.watch", &json!({ "mode": "live" }))
        .unwrap_err();
    assert!(watch.is("not_configured"), "{watch}");
}
