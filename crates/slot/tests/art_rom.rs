use slot::art::rom::cached_crc;

fn rom_at(root: &std::path::Path, bytes: &[u8]) -> std::path::PathBuf {
    std::fs::create_dir_all(root.join("Games/NDS")).unwrap();
    let p = root.join("Games/NDS/Kart.nds");
    std::fs::write(&p, bytes).unwrap();
    p
}

#[test]
fn the_crc_cache_follows_the_rom() {
    {
        let d = tempfile::tempdir().unwrap();
        let p = rom_at(d.path(), b"first bytes!");
        cached_crc(d.path(), &p).unwrap();
        std::fs::write(&p, b"a longer set of bytes").unwrap();
        assert_eq!(
            cached_crc(d.path(), &p).unwrap(),
            crc32fast::hash(b"a longer set of bytes")
        );
    }
    {
        let d = tempfile::tempdir().unwrap();
        let p = rom_at(d.path(), b"first bytes!");
        std::fs::create_dir_all(d.path().join("Cache/art")).unwrap();
        std::fs::write(
            d.path().join("Cache/art/crc.txt"),
            "Games/NDS/Kart.nds\tnope\n\n\t\t\t\n",
        )
        .unwrap();
        assert_eq!(
            cached_crc(d.path(), &p).unwrap(),
            crc32fast::hash(b"first bytes!")
        );
    }
}
