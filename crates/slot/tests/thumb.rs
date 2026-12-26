use slot::thumb;
use slot_retro::{GBA_H, GBA_W};

#[test]
fn a_short_frame_is_not_a_thumbnail() {
    assert!(thumb::png(&[]).is_none());
    assert!(thumb::png(&vec![0u8; (GBA_W * GBA_H * 4) as usize - 4]).is_none());
}
