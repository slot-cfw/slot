use slot_ui::hand::{hand_font, reveal};

fn ink_sum(cov: &[u8]) -> u64 {
    cov.iter().map(|a| *a as u64).sum()
}

#[test]
fn missing_characters_still_write() {
    let font = hand_font().expect("NoSmear loads");
    let w = font.write("Pokémon ア", &[], "Pokemon", 264, 136, [40, 40, 40]);
    assert!(ink_sum(&w.ink) > 0);
    let frames = reveal(&w, 64);
    assert_eq!(frames.len(), 64);
    let last = ink_sum(&frames[63].0) as f64;
    assert!(last >= ink_sum(&w.ink) as f64 * 0.99, "last frame {last}");
}
