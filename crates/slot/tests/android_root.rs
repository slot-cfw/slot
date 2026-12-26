use std::path::Path;

use slot::root::android_root;

fn card(storage: &Path, name: &str, games: bool) {
    std::fs::create_dir_all(storage.join(name)).unwrap();
    if games {
        std::fs::create_dir_all(storage.join(name).join("Games")).unwrap();
    }
}

#[test]
fn the_card_is_the_first_real_volume_with_games() {
    {
        let d = tempfile::tempdir().unwrap();
        card(d.path(), "emulated", false);
        card(d.path(), "33AC-1403", true);
        assert_eq!(android_root(d.path()), d.path().join("33AC-1403"));
    }
    {
        let d = tempfile::tempdir().unwrap();
        card(d.path(), "33AC-1403", false);
        assert_eq!(android_root(d.path()), d.path().join("emulated/0/Slot"));
    }
    {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("emulated/Games")).unwrap();
        std::fs::create_dir_all(d.path().join("self/Games")).unwrap();
        assert_eq!(android_root(d.path()), d.path().join("emulated/0/Slot"));
    }
    {
        let d = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(elsewhere.path().join("Games")).unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), d.path().join("sdcard0")).unwrap();
        assert_eq!(android_root(d.path()), d.path().join("emulated/0/Slot"));
    }
    {
        let d = tempfile::tempdir().unwrap();
        card(d.path(), "BBBB-0000", true);
        card(d.path(), "AAAA-0000", true);
        assert_eq!(android_root(d.path()), d.path().join("AAAA-0000"));
    }
    {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("33AC-1403/games")).unwrap();
        assert_eq!(android_root(d.path()), d.path().join("33AC-1403"));
    }
}
