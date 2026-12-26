use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use slot::art::index::ArtIndex;
use slot::art::jobs::{fetch_missing_with, load_index, ArtEvent, IndexFetch};
use slot::art::make::Kind;
use slot::update::UpdateFail;

const ART: &str = "https://art.slot-cfw.fyi/";

fn encode(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(rgba).unwrap();
    }
    out
}

fn scan_png() -> Vec<u8> {
    encode(600, 310, &[90, 60, 200, 255].repeat(600 * 310))
}

fn size_of(path: &Path) -> (u32, u32) {
    let bytes = std::fs::read(path).unwrap();
    let info = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    (info.info().width, info.info().height)
}

fn card(roms: &[(&str, &[u8])]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Games/GBA")).unwrap();
    for (name, bytes) in roms {
        std::fs::write(d.path().join("Games/GBA").join(name), bytes).unwrap();
    }
    d
}

fn rom(seed: u8) -> Vec<u8> {
    let mut r = vec![seed; 0x200];
    r[0] = seed;
    r
}

fn index_for(entries: &[(u32, &str)]) -> ArtIndex {
    let body: Vec<String> = entries
        .iter()
        .map(|(crc, fields)| format!("\"{crc:08X}\":{{{fields}}}"))
        .collect();
    ArtIndex::parse(&format!("{{{}}}", body.join(","))).unwrap()
}

fn run(
    root: &Path,
    kind: Kind,
    index: &ArtIndex,
    served: HashMap<String, Vec<u8>>,
    cancel_after: Option<usize>,
) -> Vec<ArtEvent> {
    let mut events = Vec::new();
    let seen = AtomicUsize::new(0);
    let fetch = |url: &str| served.get(url).cloned().ok_or(UpdateFail::Download);
    let cancelled = || cancel_after.is_some_and(|n| seen.load(Ordering::SeqCst) >= n);
    fetch_missing_with(root, kind, index, &fetch, &cancelled, &mut |e| {
        if matches!(e, ArtEvent::Landed { .. }) {
            seen.fetch_add(1, Ordering::SeqCst);
        }
        events.push(e);
    });
    events
}

#[test]
fn a_label_lands_from_webp_or_png() {
    {
        let a = rom(1);
        let d = card(&[("A.gba", &a)]);
        let index = index_for(&[(
            crc32fast::hash(&a),
            r#""support-texture":"GBA/support-texture/a.png""#,
        )]);
        let webp = webp_of(600, 310, &[90, 60, 200, 255].repeat(600 * 310));
        let asked = std::sync::Mutex::new(Vec::new());
        let fetch = |url: &str| {
            asked.lock().unwrap().push(url.to_string());
            match url.ends_with(".webp") {
                true => Ok(webp.clone()),
                false => Err(UpdateFail::Download),
            }
        };
        fetch_missing_with(d.path(), Kind::Real, &index, &fetch, &|| false, &mut |_| {});
        assert_eq!(size_of(&d.path().join("Labels/GBA/A.png")), (1280, 661));
        assert_eq!(
            asked.into_inner().unwrap(),
            vec![format!("{ART}GBA/support-texture/a.webp")]
        );
    }
    {
        let a = rom(1);
        let d = card(&[("A.gba", &a)]);
        let crc = crc32fast::hash(&a);
        let index = index_for(&[(crc, r#""support-texture":"GBA/support-texture/a.png""#)]);
        let served = HashMap::from([(format!("{ART}GBA/support-texture/a.png"), scan_png())]);
        let cart = slot::art::rom::missing_art(d.path()).remove(0);
        let events = run(d.path(), Kind::Real, &index, served, None);
        assert!(
            slot::label_cache::cache_path(d.path(), &cart).is_file(),
            "the shelf would decode it cold"
        );
        assert!(matches!(events[0], ArtEvent::Counted(1)), "{events:?}");
        assert!(
            matches!(&events[1], ArtEvent::Landed { stem, .. } if stem == "A"),
            "{events:?}"
        );
        assert!(
            matches!(&events[2], ArtEvent::Done { landed: 1, missed } if missed.is_empty()),
            "{events:?}"
        );
        assert_eq!(size_of(&d.path().join("Labels/GBA/A.png")), (1280, 661));
    }
}

#[test]
fn html_from_the_server_is_missed() {
    let a = rom(4);
    let d = card(&[("A.gba", &a)]);
    let index = index_for(&[(
        crc32fast::hash(&a),
        r#""support-texture":"GBA/support-texture/a.png""#,
    )]);
    let served = HashMap::from([(
        format!("{ART}GBA/support-texture/a.png"),
        b"<html>oops</html>".to_vec(),
    )]);
    let events = run(d.path(), Kind::Real, &index, served, None);
    assert!(matches!(&events[1], ArtEvent::Missed { .. }), "{events:?}");
    assert!(!d.path().join("Labels/GBA/A.png").exists());
}

#[test]
fn a_label_that_appears_is_kept() {
    let a = rom(5);
    let d = card(&[("A.gba", &a)]);
    let index = index_for(&[(
        crc32fast::hash(&a),
        r#""support-texture":"GBA/support-texture/a.png""#,
    )]);
    let served = HashMap::from([(format!("{ART}GBA/support-texture/a.png"), scan_png())]);
    let mut events = Vec::new();
    let fetch = |url: &str| {
        std::fs::create_dir_all(d.path().join("Labels/GBA")).unwrap();
        std::fs::write(d.path().join("Labels/GBA/A.png"), b"mine").unwrap();
        served.get(url).cloned().ok_or(UpdateFail::Download)
    };
    fetch_missing_with(d.path(), Kind::Real, &index, &fetch, &|| false, &mut |e| {
        events.push(e)
    });
    assert_eq!(
        std::fs::read(d.path().join("Labels/GBA/A.png")).unwrap(),
        b"mine"
    );
    assert!(
        !events.iter().any(|e| matches!(e, ArtEvent::Landed { .. })),
        "{events:?}"
    );
}

const INDEX: &str = r#"{"0000ABCD":{"wheel":"w.png"}}"#;

#[test]
fn losing_the_network_ends_the_run() {
    let (a, b) = (rom(8), rom(9));
    let d = card(&[("A.gba", &a), ("B.gba", &b)]);
    let index = index_for(&[
        (
            crc32fast::hash(&a),
            r#""support-texture":"GBA/support-texture/a.png""#,
        ),
        (
            crc32fast::hash(&b),
            r#""support-texture":"GBA/support-texture/a.png""#,
        ),
    ]);
    let mut events = Vec::new();
    let fetch = |_: &str| Err(UpdateFail::Offline);
    fetch_missing_with(d.path(), Kind::Real, &index, &fetch, &|| false, &mut |e| {
        events.push(e)
    });
    assert!(
        matches!(events.last(), Some(ArtEvent::Failed(UpdateFail::Offline))),
        "{events:?}"
    );
    assert!(
        !events.iter().any(|e| matches!(e, ArtEvent::Missed { .. })),
        "{events:?}"
    );
}

#[test]
fn a_broken_cache_sends_no_etag() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("Cache/art");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.json"), b"").unwrap();
    std::fs::write(dir.join("index.etag"), b"\"v1\"").unwrap();
    let mut asked = Vec::new();
    let index = load_index(d.path(), &mut |etag| {
        asked.push(etag.map(str::to_string));
        Ok(IndexFetch::Fresh {
            body: INDEX.as_bytes().to_vec(),
            etag: None,
        })
    })
    .unwrap();
    assert_eq!(asked, vec![None]);
    assert!(index.get(0xABCD).is_some());
}

#[test]
fn a_new_run_does_not_undo_a_stop() {
    let mut runs = slot::art::jobs::Runs::default();
    let first = runs.start();
    runs.cancel();
    let second = runs.start();
    assert!(first.load(std::sync::atomic::Ordering::SeqCst));
    assert!(!second.load(std::sync::atomic::Ordering::SeqCst));
}

mod one_cart {
    use super::*;
    use slot::art::jobs::studio_art_with;
    use slot::art::make::{apply_label, keep_existing, kept_label, label_path, STUDIO_CACHE};

    fn wheel() -> Vec<u8> {
        encode(200, 80, &[255, 255, 255, 255].repeat(200 * 80))
    }

    fn setup() -> (tempfile::TempDir, slot_store::Cart, Vec<u8>) {
        let a = rom(10);
        let d = card(&[("A.gba", &a)]);
        let cart = slot::art::rom::missing_art(d.path()).remove(0);
        (d, cart, a)
    }

    fn grained(rgb: [u8; 3], w: u32, h: u32) -> Vec<u8> {
        let rgba: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                let n = (i % 7) as u8;
                [rgb[0] + n, rgb[1] + n, rgb[2] + n, 255]
            })
            .collect();
        encode(w, h, &rgba)
    }

    #[test]
    fn worn_label_is_matched_by_look() {
        {
            let (d, cart, a) = setup();
            let index = index_for(&[(crc32fast::hash(&a), r#""support-texture":"r.png""#)]);
            let first = HashMap::from([(
                format!("{ART}r.png"),
                encode(600, 310, &[90, 60, 200, 255].repeat(600 * 310)),
            )]);
            let got = studio_art_with(d.path(), &cart, &index, &mut |u: &str| {
                first.get(u).cloned().ok_or(UpdateFail::Download)
            });
            apply_label(d.path(), &cart, got.real.as_deref()).unwrap();
            let again = HashMap::from([(format!("{ART}r.webp"), grained([87, 57, 197], 600, 310))]);
            let art = studio_art_with(d.path(), &cart, &index, &mut |u: &str| {
                again.get(u).cloned().ok_or(UpdateFail::Download)
            });
            assert!(art.real.is_none());
            assert!(art.duplicates);
        }
        {
            let (d, cart, a) = setup();
            let index = index_for(&[(crc32fast::hash(&a), r#""support-texture":"r.png""#)]);
            let first = HashMap::from([(format!("{ART}r.png"), grained([90, 60, 200], 600, 310))]);
            let got = studio_art_with(d.path(), &cart, &index, &mut |u: &str| {
                first.get(u).cloned().ok_or(UpdateFail::Download)
            });
            apply_label(d.path(), &cart, got.real.as_deref()).unwrap();
            let again = HashMap::from([(format!("{ART}r.png"), grained([120, 60, 200], 600, 310))]);
            let art = studio_art_with(d.path(), &cart, &index, &mut |u: &str| {
                again.get(u).cloned().ok_or(UpdateFail::Download)
            });
            assert!(art.real.is_some());
            assert!(!art.duplicates);
        }
        {
            use slot_ui::house_label::{logo_tag, untagged};
            let (d, cart, a) = setup();
            let index = index_for(&[(crc32fast::hash(&a), r#""wheel":"w.png""#)]);
            let served = HashMap::from([(format!("{ART}w.png"), wheel())]);
            let mut fetch = |u: &str| served.get(u).cloned().ok_or(UpdateFail::Download);
            let first = studio_art_with(d.path(), &cart, &index, &mut fetch);
            let made = std::fs::read(first.logo.as_ref().unwrap()).unwrap();
            let label = label_path(d.path(), &cart);
            std::fs::create_dir_all(label.parent().unwrap()).unwrap();
            std::fs::write(&label, untagged(&made)).unwrap();
            let art = studio_art_with(d.path(), &cart, &index, &mut fetch);
            assert!(art.logo.is_none(), "offered the label it already wears");
            assert!(art.wheel.is_some());
            assert_eq!(art.logo_worn, logo_tag(&made));
            assert_eq!(logo_tag(&std::fs::read(&label).unwrap()), logo_tag(&made));
        }
    }

    #[test]
    fn apply_then_existing_restores_the_bytes() {
        let (d, cart, _a) = setup();
        let path = label_path(d.path(), &cart);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"mine").unwrap();
        let new = d.path().join("new.png");
        std::fs::write(&new, b"theirs").unwrap();
        keep_existing(d.path(), &cart).unwrap();
        apply_label(d.path(), &cart, Some(&new)).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"theirs");
        let kept = d.path().join(STUDIO_CACHE).join("existing.png");
        apply_label(d.path(), &cart, Some(&kept)).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"mine");
    }

    #[test]
    fn a_same_second_same_size_rewrite_is_not_served_from_the_cache() {
        let (d, mut cart, _a) = setup();
        let path = label_path(d.path(), &cart);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let (red, blue) = (d.path().join("red.png"), d.path().join("blue.png"));
        std::fs::write(&red, encode(4, 4, &[200, 10, 10, 255].repeat(16))).unwrap();
        std::fs::write(&blue, encode(4, 4, &[10, 10, 200, 255].repeat(16))).unwrap();
        assert_eq!(
            std::fs::metadata(&red).unwrap().len(),
            std::fs::metadata(&blue).unwrap().len()
        );
        cart.label = Some(path.clone());
        apply_label(d.path(), &cart, Some(&red)).unwrap();
        let first = std::fs::metadata(&path).unwrap().modified().unwrap();
        let old = slot::label_cache::label_art(d.path(), &cart).unwrap();
        apply_label(d.path(), &cart, Some(&blue)).unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(first).unwrap();
        drop(file);
        let new = slot::label_cache::label_art(d.path(), &cart).unwrap();
        assert_ne!(old, new, "the cache served the old art");
    }

    #[test]
    fn putting_back_needs_the_kept_label_when_the_cart_had_one() {
        let (d, mut cart, _a) = setup();
        assert_eq!(kept_label(d.path(), &cart).unwrap(), None);
        let path = label_path(d.path(), &cart);
        cart.label = Some(path.clone());
        assert!(kept_label(d.path(), &cart).is_err());
        let kept = d.path().join(STUDIO_CACHE).join("existing.png");
        std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
        std::fs::write(&kept, b"mine").unwrap();
        assert_eq!(kept_label(d.path(), &cart).unwrap(), Some(kept));
    }
}

#[test]
fn a_fetch_cancelled_before_it_starts_still_ends() {
    use slot::art::jobs::{art_jobs, ArtEvent, ArtJob};
    use slot::art::make::Kind;
    let d = card(&[]);
    let mut jobs = art_jobs(d.path().to_path_buf());
    jobs.ask(ArtJob::FetchMissing(Kind::Real));
    jobs.ask(ArtJob::Cancel);
    for _ in 0..500 {
        if matches!(
            jobs.take(),
            Some(ArtEvent::Done { .. } | ArtEvent::Failed(_))
        ) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the fetch never reported an end");
}

fn webp_of(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    image_webp::WebPEncoder::new(&mut out)
        .encode(rgba, w, h, image_webp::ColorType::Rgba8)
        .unwrap();
    out
}
