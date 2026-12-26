mod common;

use common::tmp_root;
use slot_store::{
    atomic_write, read_slot_state, sweep_temps, write_slot_state, Appearance, Core, GbPalette,
    Platform, Recent, Shader, SlotState, WallpaperPick, WallpaperTint, Zone,
};
use tempfile::tempdir;

#[test]
fn a_temp_left_by_an_interrupted_write_is_swept_and_nothing_else() {
    let d = tempdir().unwrap();
    let deep = d.path().join("States/GBA/mgba/Emerald");
    std::fs::create_dir_all(&deep).unwrap();
    let stray = deep.join(".resume.state.4242.7.tmp");
    let mine = deep.join(format!(".resume.state.{}.0.tmp", std::process::id()));
    let keep = [
        deep.join("resume.state"),
        deep.join(".hidden.tmp"),
        deep.join("notes.4242.7.tmp"),
        d.path().join(".x.y.tmp"),
    ];
    for p in keep.iter().chain([&stray, &mine]) {
        std::fs::write(p, b"bytes").unwrap();
    }
    sweep_temps(d.path());
    assert!(
        !stray.exists(),
        "a temp from an earlier run was left behind"
    );
    assert!(mine.exists(), "swept a temp this run may still be writing");
    for p in &keep {
        assert!(p.exists(), "swept {}", p.display());
    }
}

#[test]
fn long_rom_names_can_be_saved() {
    {
        let d = tempdir().unwrap();
        for len in [8usize, 100, 200, 239, 240, 245, 250, 251] {
            let p = d.path().join(format!("{}.sav", "a".repeat(len)));
            if std::fs::write(&p, b"control").is_err() {
                continue;
            }
            atomic_write(&p, b"save")
                .unwrap_or_else(|e| panic!("{len} character name: {e}, and a plain write took it"));
            assert_eq!(std::fs::read(&p).unwrap(), b"save");
        }
    }
    {
        let d = tempdir().unwrap();
        for pad in 0..3 {
            let p = d
                .path()
                .join(format!("{}{}.sav", "x".repeat(pad), "ポ".repeat(82)));
            if std::fs::write(&p, b"control").is_err() {
                continue;
            }
            atomic_write(&p, b"save")
                .unwrap_or_else(|e| panic!("a Japanese cart name, pad {pad}: {e}"));
            assert_eq!(std::fs::read(&p).unwrap(), b"save");
        }
    }
}

#[test]
fn a_damaged_slot_state_reads_as_default() {
    {
        let d = tmp_root();
        std::fs::write(d.path().join("Config/slot.state"), b"\x00\xff not json").unwrap();
        assert_eq!(read_slot_state(d.path()), SlotState::default());
    }
    {
        let d = tmp_root();
        std::fs::write(
            d.path().join("Config/slot.state"),
            "cart=Emerald\nbrightness=3\nblue_light=1\n",
        )
        .unwrap();
        assert_eq!(read_slot_state(d.path()), SlotState::default());
    }
    {
        let d = tmp_root();
        for body in [
            "cart=\nbrightness=10\nblue_light=1\nvolume=50\n",
            "cart=\nbrightness=3\nblue_light=10\nvolume=50\n",
            "cart=\nbrightness=3\nblue_light=1\nvolume=101\n",
        ] {
            std::fs::write(d.path().join("Config/slot.state"), body).unwrap();
            assert_eq!(
                read_slot_state(d.path()),
                SlotState::default(),
                "accepted {body:?}"
            );
        }
    }
    {
        let d = tmp_root();
        for body in [
        "cart=\nbrightness=5\nblue_light=0\nvolume=60\nmuted=0\nclock_set=1\nutc_offset_min=900\n",
        "cart=\nbrightness=5\nblue_light=0\nvolume=60\nmuted=0\nclock_set=1\nutc_offset_min=-780\n",
    ] {
        std::fs::write(d.path().join("Config/slot.state"), body).unwrap();
        assert_eq!(read_slot_state(d.path()), SlotState::default(), "{body}");
    }
    }
}

#[test]
fn every_setting_round_trips() {
    {
        let d = tmp_root();
        let s = SlotState {
            cart: Some("Cheats = On".into()),
            brightness: 0,
            dim: 2,
            volume: 71,
            muted: true,
            clock_set: true,
            ..SlotState::default()
        };
        write_slot_state(d.path(), &s).unwrap();
        assert_eq!(read_slot_state(d.path()), s);
    }
    {
        let d = tmp_root();
        let s = SlotState {
            clock_set: true,
            colour_correction_gba: true,
            colour_correction_gb: false,
            shader_gba: Shader::Dot,
            shader_gb: Shader::Off,
            gb_palettes: true,
            gb_palette: GbPalette::parse("GBC Dark Green →A").unwrap(),
            wallpaper_tint: WallpaperTint::Medium,
            colour_correction_gbc: true,
            shader_gbc: Shader::Shimmerless,
            shelf: Some("gba".into()),
            shelf_cart: Some(Recent {
                platform: Platform::Gba,
                stem: "Drill Dozer".into(),
            }),
            ..SlotState::default()
        };
        write_slot_state(d.path(), &s).unwrap();
        assert_eq!(read_slot_state(d.path()), s);
        let text = std::fs::read_to_string(d.path().join("Config/slot.state")).unwrap();
        for line in [
            "colour_correction_gba=1",
            "colour_correction_gb=0",
            "shader_gba=dot",
            "shader_gb=off",
            "gb_palettes=1",
            "gb_palette=GBC Dark Green →A",
            "appearance=dark",
            "wallpaper_tint=medium",
            "colour_correction_gbc=1",
            "shader_gbc=shimmerless",
            "shelf=gba",
            "shelf_cart=gba/Drill Dozer",
        ] {
            assert!(text.lines().any(|l| l == line), "no {line} in {text:?}");
        }
    }
    {
        for platform in Platform::ALL {
            let d = tmp_root();
            let s = SlotState {
                cart: Some("Tetris".into()),
                cart_platform: Some(platform),
                clock_set: true,
                ..SlotState::default()
            };
            write_slot_state(d.path(), &s).unwrap();
            assert_eq!(
                read_slot_state(d.path()),
                s,
                "{platform:?} did not come back"
            );
            let text = std::fs::read_to_string(d.path().join("Config/slot.state")).unwrap();
            let want = format!("cart_platform={}", platform.dir_name().to_lowercase());
            assert!(text.lines().any(|l| l == want), "no {want} in {text:?}");
        }
    }
    {
        let d = tmp_root();
        std::fs::create_dir_all(d.path().join("Config")).unwrap();
        write_slot_state(
            d.path(),
            &SlotState {
                blue_light: 7,
                ..SlotState::default()
            },
        )
        .unwrap();
        assert_eq!(read_slot_state(d.path()).blue_light, 7);
    }
}

#[test]
fn slot_state_from_older_versions_loads() {
    {
        let d = tmp_root();
        std::fs::write(
        d.path().join("Config/slot.state"),
        "cart=Emerald\nbrightness=3\nblue_light=1\nvolume=40\nmuted=1\nclock_set=1\nutc_offset_min=-300\n",
    )
    .unwrap();
        assert_eq!(
            read_slot_state(d.path()),
            SlotState {
                cart: Some("Emerald".into()),
                cart_platform: None,
                brightness: 3,
                blue_light: 1,
                dim: 0,
                volume: 40,
                volume_hp: 40,
                muted: true,
                muted_hp: true,
                clock_set: true,
                zone: Zone::for_offset(
                    -300,
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs() as i64
                ),
                clock_24h: true,
                colour_correction_gba: false,
                colour_correction_gb: false,
                colour_correction_gbc: false,
                shader_gba: Shader::Grid,
                shader_gb: Shader::Simpletex,
                shader_gbc: Shader::Simpletex,
                gb_palettes: false,
                gb_palette: GbPalette::DEFAULT,
                appearance: Appearance::Dark,
                wallpaper: WallpaperPick::Default,
                wallpaper_tint: WallpaperTint::Off,
                show_recents: false,
                wifi_off: false,
                network_time: false,
                gb_core: Core::Mgba,
                recents: Vec::new(),
                favorites: Vec::new(),
                shelf: None,
                shelf_cart: None,
                ..SlotState::default()
            }
        );
    }
    {
        let d = tmp_root();
        std::fs::create_dir_all(d.path().join("Config")).unwrap();
        std::fs::write(
        d.path().join("Config/slot.state"),
        "cart=\nbrightness=3\nvolume=37\nmuted=0\nclock_set=1\nzone=America/New_York\nappearance=light\n",
    )
    .unwrap();
        let s = slot_store::read_slot_state(d.path());
        assert_eq!(s.volume, 37);
        assert_eq!(s.brightness, 3);
    }
    {
        let d = tmp_root();
        std::fs::create_dir_all(d.path().join("Config")).unwrap();
        std::fs::write(
        d.path().join("Config/slot.state"),
        "cart=\ncart_platform=\nbrightness=4\nblue_light=2\nvolume=41\nvolume_hp=60\nmuted=0\nmuted_hp=0\nclock_set=1\nzone=America/New_York\nclock_24h=1\nnetwork_time=1\nrumble=1\nff_speed=6\nff_sound=0\ncolour_correction_gba=0\ncolour_correction_gb=0\nshader_gba=dot\nshader_gb=simpletex\nrewind=1\ngb_palettes=0\ngb_palette=GB - DMG\nappearance=light\nwallpaper=default\ncolour_correction_gbc=0\nshader_gbc=simpletex\ndim=0\nsaturation=3\ncontrast=2\nwallpaper_tint=off\nwallpapers_given=1\nshow_recents=0\nshow_titles=0\nbattery_display=both\ngb_core=gambatte\nleft_stick_dpad=1\nresume_insert=1\nresume_power_on=1\nbezel_gba=ags102\nbezel_gb=ags102\nbezel_gbc=ags102\noverlay_gba=\noverlay_gb=\noverlay_gbc=\nscale_gba=fit\nscale_gb=spframe\nscale_gbc=spframe\nstretch_gb=classic\nstretch_gbc=classic\nblending_gba=mix\nblending_gb=off\nblending_gbc=off\nshelf=\nshelf_cart=\nshelf_mode=all\nkid_mode=off\nkid_shelf=all\ncollection=\ngba_video=0\n",
    )
    .unwrap();
        let s = slot_store::read_slot_state(d.path());
        assert_eq!(s.volume, 41);
        assert_eq!(s.brightness, 4);
        assert_eq!(s.appearance, slot_store::Appearance::Light);
    }
}

fn ds_build() -> Option<Platform> {
    #[cfg(feature = "nds")]
    {
        Some(Platform::Nds)
    }
    #[cfg(not(feature = "nds"))]
    {
        None
    }
}

#[test]
fn a_bad_optional_setting_keeps_the_rest() {
    {
        let d = tmp_root();
        let known = "cart=Tetris\nbrightness=3\nblue_light=1\nvolume=40\nmuted=0\nclock_set=1\nutc_offset_min=0\n";
        for (line, want) in [
            ("cart_platform=\n", None),
            ("cart_platform=nes\n", None),
            ("cart_platform=gameboy\n", None),
            ("cart_platform=0\n", None),
            ("cart_platform=nds\n", ds_build()),
            ("cart_platform=GBA\n", Some(Platform::Gba)),
            ("cart_platform=Gbc\n", Some(Platform::Gbc)),
        ] {
            std::fs::write(d.path().join("Config/slot.state"), format!("{known}{line}")).unwrap();
            let s = read_slot_state(d.path());
            assert_eq!(s.cart_platform, want, "read {line:?} wrong");
            assert_eq!(
                (s.cart.as_deref(), s.brightness, s.volume, s.clock_set),
                (Some("Tetris"), 3, 40, true),
                "{line:?} took the rest of the card with it"
            );
        }
    }
    {
        let d = tmp_root();
        let known = "cart=Emerald\nbrightness=3\nblue_light=1\nvolume=40\nmuted=0\nclock_set=1\nutc_offset_min=0\n";
        for bad in [
            "",
            "gb_palette=\n",
            "gb_palette=Purple\n",
            "gb_palettes=2\ngb_palette=dmg green\n",
        ] {
            std::fs::write(d.path().join("Config/slot.state"), format!("{known}{bad}")).unwrap();
            let s = read_slot_state(d.path());
            assert_eq!(
                s.cart.as_deref(),
                Some("Emerald"),
                "{bad:?} lost the other settings"
            );
            assert!(!s.gb_palettes, "{bad:?} turned palettes on");
            assert_eq!(s.gb_palette, GbPalette::DEFAULT, "{bad:?}");
        }
    }
    {
        let d = tmp_root();
        let known = "cart=Emerald\nbrightness=3\nblue_light=1\nvolume=40\nmuted=0\nclock_set=1\nutc_offset_min=0\n";
        for (line, want) in [
            ("wallpaper_tint=high", WallpaperTint::High),
            ("wallpaper_tint=blinding", WallpaperTint::Off),
        ] {
            std::fs::write(
                d.path().join("Config/slot.state"),
                format!("{known}wallpaper=a.png\n{line}\n"),
            )
            .unwrap();
            let s = read_slot_state(d.path());
            assert_eq!(s.wallpaper, WallpaperPick::File("a.png".into()), "{line}");
            assert_eq!(s.wallpaper_tint, want, "{line}");
        }
    }
    {
        let d = tmp_root();
        std::fs::write(
            d.path().join("Config/slot.state"),
            "cart=Emerald\nbrightness=3\nfrom_a_later_build=7\nblue_light=1\nvolume=40\nmuted=1\n\
         no equals sign at all\nclock_set=1\nutc_offset_min=-300\n",
        )
        .unwrap();
        let s = read_slot_state(d.path());
        assert_eq!(
            s.cart.as_deref(),
            Some("Emerald"),
            "the file was thrown away"
        );
        assert_eq!(
            (
                s.brightness,
                s.volume,
                s.muted,
                s.clock_set,
                s.zone.offset_min(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs() as i64
                )
            ),
            (3, 40, true, true, -300)
        );
    }
}

#[test]
fn a_written_state_still_carries_the_key_v1_16_requires() {
    let d = tmp_root();
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    write_slot_state(d.path(), &SlotState::default()).unwrap();
    let text = std::fs::read_to_string(d.path().join("Config/slot.state")).unwrap();
    assert!(text.lines().any(|l| l == "blue_light=0"), "{text}");
}
