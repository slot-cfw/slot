use slot_store::{core_for_platform, write_selected_core, Core, Platform};
use tempfile::tempdir;

fn root_with(ini: Option<&str>) -> tempfile::TempDir {
    let d = tempdir().unwrap();
    std::fs::create_dir(d.path().join("Config")).unwrap();
    if let Some(text) = ini {
        std::fs::write(d.path().join("Config/selected_core.txt"), text).unwrap();
    }
    d
}

#[test]
fn a_core_the_platform_cannot_run_is_ignored() {
    {
        let d = root_with(Some("Tetris = gpsp\n"));
        assert_eq!(
            core_for_platform(d.path(), "Tetris", Platform::Gb, Core::Mgba),
            Core::Mgba
        );
        assert_eq!(
            core_for_platform(d.path(), "Tetris", Platform::Gbc, Core::Mgba),
            Core::Mgba
        );
    }
    {
        let d = tempdir().unwrap();
        write_selected_core(d.path(), Platform::Gb, "Tetris", Core::Gpsp).unwrap();
        assert_eq!(
            core_for_platform(d.path(), "Tetris", Platform::Gb, Core::Gambatte),
            Core::Gambatte
        );
    }
}

#[test]
fn a_core_choice_belongs_to_one_system() {
    {
        let d = root_with(None);
        write_selected_core(d.path(), Platform::Gba, "Harry Potter", Core::Gpsp).unwrap();
        write_selected_core(d.path(), Platform::Gbc, "Harry Potter", Core::Mgba).unwrap();
        assert_eq!(
            core_for_platform(d.path(), "Harry Potter", Platform::Gba, Core::Gambatte),
            Core::Gpsp
        );
        assert_eq!(
            core_for_platform(d.path(), "Harry Potter", Platform::Gbc, Core::Gambatte),
            Core::Mgba
        );
    }
    {
        let d = root_with(Some("Harry Potter = mgba\n"));
        assert_eq!(
            core_for_platform(d.path(), "Harry Potter", Platform::Gba, Core::Gambatte),
            Core::Mgba
        );
        assert_eq!(
            core_for_platform(d.path(), "Harry Potter", Platform::Gbc, Core::Gambatte),
            Core::Mgba
        );
    }
    {
        let d = root_with(Some("GBC/Harry Potter = gambatte\nHarry Potter = mgba\n"));
        assert_eq!(
            core_for_platform(d.path(), "Harry Potter", Platform::Gbc, Core::Mgba),
            Core::Gambatte
        );
    }
    {
        let d = root_with(Some("Emerald = mgba\n"));
        write_selected_core(d.path(), Platform::Gba, "Emerald", Core::Gpsp).unwrap();
        let text = std::fs::read_to_string(d.path().join("Config/selected_core.txt")).unwrap();
        assert_eq!(text, "GBA/Emerald = gpsp\n");
    }
}
