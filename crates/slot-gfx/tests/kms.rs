use std::time::Duration;

use slot_gfx::{free_crtc, retry_until};

#[test]
fn each_panel_gets_a_crtc_of_its_own() {
    {
        assert_eq!(free_crtc(52, 0b11, &[51, 52], &[]), Some(52));
    }
    {
        assert_eq!(free_crtc(0, 0b11, &[51, 52], &[51]), Some(52));
        assert_eq!(free_crtc(51, 0b11, &[51, 52], &[51]), Some(52));
    }
    {
        assert_eq!(free_crtc(0, 0b10, &[51, 52], &[]), Some(52));
        assert_eq!(free_crtc(0, 0b01, &[51, 52], &[51]), None);
    }
}

#[test]
fn waits_for_the_boot_logo_to_let_go_of_the_display() {
    let mut calls = 0;
    let got = retry_until(
        || {
            calls += 1;
            calls == 3
        },
        10,
        Duration::ZERO,
    );
    assert!(got);
    assert_eq!(calls, 3);
}

#[test]
fn flips_never_block_drop_the_newest_frame_or_leak_buffers() {
    {
        let mut q = slot_gfx::FlipQueue::default();
        q.submit(1);
        let step = q.submit(2);
        assert_eq!((step.flip, step.release), (None, None));
    }
    {
        let mut q = slot_gfx::FlipQueue::default();
        q.submit(1);
        q.submit(2);
        let step = q.submit(3);
        assert_eq!((step.flip, step.release), (None, Some(2)));
        let step = q.retire();
        assert_eq!(step.flip, Some(3));
    }
    {
        let mut q = slot_gfx::FlipQueue::default();
        q.show(0);
        q.submit(1);
        q.submit(2);
        let step = q.retire();
        assert_eq!((step.flip, step.release), (Some(2), Some(0)));
        let step = q.retire();
        assert_eq!((step.flip, step.release), (None, Some(1)));
        assert_eq!(q.submit(3).flip, Some(3));
    }
    {
        let mut q = slot_gfx::FlipQueue::default();
        q.submit(1);
        assert_eq!(q.flip_failed(), Some(1));
        assert_eq!(q.submit(2).flip, Some(2));
    }
}
