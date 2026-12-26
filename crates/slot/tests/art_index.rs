use slot::art::index::ArtIndex;

#[test]
fn the_index_reads_every_entry_shape() {
    {
        let index = ArtIndex::parse(
        r#"{"31CB6526":{"support-texture":"GB/support-texture/31CB6526.png","wheel":"GB/wheel/31CB6526.png","look":{"ground":"473d88","sure":false,"band":null}}}"#,
    )
    .unwrap();
        let entry = index.get(0x31CB6526).unwrap();
        assert_eq!(
            entry.real.as_deref(),
            Some("GB/support-texture/31CB6526.png")
        );
        assert_eq!(entry.logo.as_deref(), Some("GB/wheel/31CB6526.png"));
        assert!(entry.look.is_none());
    }
    {
        let index = ArtIndex::parse(
        r#"{"gba-video-x":{"crcs":["1029FC8D","6443554B"],"wheel":"GBA/wheel/gba-video-x.png"}}"#,
    )
    .unwrap();
        let entry = index.get(0x6443554B).unwrap();
        assert_eq!(entry.logo.as_deref(), Some("GBA/wheel/gba-video-x.png"));
        assert!(index.get(0x1029FC8D).is_some());
    }
    {
        let index = ArtIndex::parse(
        r#"{"00787832":{"look":{"ground":"f9ca06","sure":true,"band":{"colour":"a67700","edge":"middle","size":0.077}}}}"#,
    )
    .unwrap();
        assert!(index.get(0x00787832).unwrap().look.is_none());
    }
    {
        assert!(ArtIndex::parse("<html>").is_none());
    }
}
