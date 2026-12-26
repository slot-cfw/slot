use slot_store::cart_shell::{layered, write_choice};
use slot_store::{Outline, ShellChoice, ShellFinish};

const PINK: ShellChoice = ShellChoice {
    outline: Outline::Notched,
    colour: [0xec, 0x94, 0xb4],
    finish: ShellFinish::Clear,
};

fn card() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Labels")).unwrap();
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    d
}

fn read(d: &tempfile::TempDir, file: &str) -> String {
    std::fs::read_to_string(d.path().join(file)).unwrap_or_default()
}

fn seen(d: &tempfile::TempDir) -> std::collections::HashMap<String, ShellChoice> {
    layered(
        &read(d, "Config/cart_shell.txt"),
        &read(d, "Labels/cart_shell.txt"),
    )
}

#[test]
fn an_accented_name_matches_however_it_is_spelled() {
    {
        let composed = "Pok\u{e9}mon";
        let decomposed = "Poke\u{301}mon";
        for (file, key) in [(composed, decomposed), (decomposed, composed)] {
            let d = tempfile::tempdir().unwrap();
            for dir in ["Games/GBA", "Labels"] {
                std::fs::create_dir_all(d.path().join(dir)).unwrap();
            }
            std::fs::write(d.path().join(format!("Games/GBA/{file}.gba")), [0u8; 0x100]).unwrap();
            std::fs::write(
                d.path().join(slot_store::LABELS_SHELL_FILE),
                format!("{key} = auto e2b413 clear\n"),
            )
            .unwrap();
            let carts = slot_store::scan(d.path()).unwrap();
            assert_eq!(
                carts[0].shell,
                ShellChoice::parse("auto e2b413 clear"),
                "a {:?} line missed a {:?} rom",
                key.as_bytes(),
                file.as_bytes()
            );
        }
    }
    {
        let d = card();
        std::fs::write(
            d.path().join("Labels/cart_shell.txt"),
            "Poke\u{301}mon = auto 112233 solid\n",
        )
        .unwrap();
        write_choice(d.path(), "Pok\u{e9}mon", Some(&PINK)).unwrap();
        assert_eq!(
            read(&d, "Labels/cart_shell.txt")
                .lines()
                .filter(|l| l.contains('='))
                .count(),
            1
        );
        assert_eq!(seen(&d).get("Pok\u{e9}mon"), Some(&PINK));
    }
}
