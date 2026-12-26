use slot_store::{
    read_carousel, read_controls, read_shortcuts, write_controls, write_shortcuts, Binding,
    CarouselKeys, Controls, Device, GameButton, Modifier, Shortcut, ShortcutKeys,
};

fn card() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    d
}

fn plain(button: Device) -> Option<Binding> {
    Some(Binding {
        modifier: None,
        button,
    })
}

fn with(modifier: Modifier, button: Device) -> Option<Binding> {
    Some(Binding {
        modifier: Some(modifier),
        button,
    })
}

#[test]
fn button_choices_survive_a_restart() {
    {
        let d = card();
        assert_eq!(read_controls(d.path()), Controls::default());
        let mut c = Controls::default();
        c.set_game(GameButton::A, plain(Device::B));
        c.set_game(GameButton::Start, None);
        c.set_game(GameButton::L, with(Modifier::Menu, Device::X));
        write_controls(d.path(), &c).unwrap();
        assert_eq!(read_controls(d.path()), c);
        assert!(d.path().join("Config/controls.txt").is_file());
    }
    {
        let d = card();
        let mut keys = ShortcutKeys::default();
        keys.set(Shortcut::SaveState, Binding::pair(Device::L1, Device::R1));
        keys.set(Shortcut::LoadState, Binding::pair(Device::Start, Device::A));
        write_shortcuts(d.path(), &keys).unwrap();
        assert_eq!(read_shortcuts(d.path()), keys);
        std::fs::write(
            d.path().join("Config/shortcuts.txt"),
            "save_state=r1+l1\nload_state=A + Select\n",
        )
        .unwrap();
        let read = read_shortcuts(d.path());
        assert_eq!(
            read.get(Shortcut::SaveState),
            Binding::pair(Device::L1, Device::R1)
        );
        assert_eq!(
            read.get(Shortcut::LoadState),
            with(Modifier::Select, Device::A)
        );
    }
    {
        let d = card();
        std::fs::write(
            d.path().join("Config/carousel.txt"),
            "previous_shelf=l1\nnext_shelf=r1\nfavorite=y\nremove_recent=x\n",
        )
        .unwrap();
        assert_eq!(read_carousel(d.path()), CarouselKeys::default());
    }
    {
        let d = card();
        let mut keys = ShortcutKeys::default();
        keys.set(Shortcut::Guide, plain(Device::F1));
        keys.set(Shortcut::Reset, Binding::pair(Device::F2, Device::Select));
        write_shortcuts(d.path(), &keys).unwrap();
        let read = read_shortcuts(d.path());
        assert_eq!(read, keys);
        assert_eq!(Binding::text(read.get(Shortcut::Guide)), "F1");
        assert_eq!(Binding::text(read.get(Shortcut::Reset)), "SEL+F2");
    }
}

#[test]
fn a_hand_written_file_reads_spaces_any_case_and_skips_what_it_cannot() {
    let d = card();
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    std::fs::write(
        d.path().join("Config/controls.txt"),
        "A = Menu+X\nstart=none\nb=nonsense\nnot_a_key=a\n",
    )
    .unwrap();
    let c = read_controls(d.path());
    assert_eq!(c.game(GameButton::A), with(Modifier::Menu, Device::X));
    assert_eq!(c.game(GameButton::Start), None);
    assert_eq!(c.game(GameButton::B), plain(Device::B));
}
