use slot::link_kind::{link_kind, serial_option, LinkKind};

#[test]
fn carts_get_the_link_hardware_their_game_uses() {
    {
        for code in ["BMGE", "BTME", "BR5E", "BRBE", "BDGE", "B4UE", "B85A"] {
            assert_eq!(link_kind(code, "", true), LinkKind::Wireless, "{code}");
        }
        for code in ["BPEE", "BPRE", "BPGE"] {
            assert_eq!(link_kind(code, "", true), LinkKind::Cable, "{code}");
        }
        for (code, title) in [
            ("BPRE", "POKEMON FIRE"),
            ("BPGE", "POKEMON LEAF"),
            ("BPEE", "POKEMON EMER"),
        ] {
            assert_eq!(link_kind(code, title, true), LinkKind::Wireless, "{code}");
        }
    }
    {
        for (code, title, clean) in [
            ("BPEE", "POKEMON EMER", false),
            ("BPRE", "PKMN RADICAL", true),
            ("ZZZZ", "POKEMON EMER", true),
            ("", "POKEMON", true),
        ] {
            assert_eq!(
                link_kind(code, title, clean),
                LinkKind::Cable,
                "{code} {title} {clean}"
            );
        }
    }
}

#[test]
fn switched_hardware_picks_the_right_gpsp_protocol() {
    {
        for (code, title) in [
            ("SLTE", "SLOT TEST"),
            ("AXVE", "POKEMON RUBY"),
            ("AWRE", "ADVANCEWARS"),
            ("", ""),
        ] {
            assert_eq!(
                serial_option(LinkKind::Wireless, LinkKind::Cable, code, title),
                "rfu",
                "{code}"
            );
        }
    }
    {
        for (code, title) in [
            ("BPEE", "POKEMON EMER"),
            ("ZZZZ", "POKEMON"),
            ("AXVE", "PKMN HACK"),
            ("AXPE", "PKMN HACK"),
            ("BPEE", "PKMN HACK"),
            ("BPRE", "PKMN HACK"),
            ("BPGE", "PKMN HACK"),
        ] {
            assert_eq!(
                serial_option(LinkKind::Cable, LinkKind::Wireless, code, title),
                "mul_poke",
                "{code} {title}"
            );
        }
    }
    {
        for (kind, code, title) in [
            (LinkKind::Cable, "SLTE", "SLOT TEST"),
            (LinkKind::Wireless, "BMGE", "MARIOGOLFADV"),
            (LinkKind::Wireless, "BPEE", "POKEMON EMER"),
            (LinkKind::Cable, "AXVE", "POKEMON RUBY"),
            (LinkKind::Cable, "AWRE", "ADVANCEWARS"),
            (LinkKind::Cable, "AW2E", "ADVANCEWARS2"),
        ] {
            assert_eq!(serial_option(kind, kind, code, title), "auto", "{code}");
        }
    }
}
