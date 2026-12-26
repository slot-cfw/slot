use slot::drc::drc_ratio;

#[test]
fn drift_correction_is_bounded_and_neutral_without_a_buffer() {
    {
        assert!(drc_ratio(0, 2048) > 1.0);
        assert!(drc_ratio(4096, 2048) < 1.0);
        assert_eq!(drc_ratio(2048, 2048), 1.0);
        for q in [0, 1, 100, 100_000] {
            let r = drc_ratio(q, 2048);
            assert!(
                (0.995..=1.005).contains(&r),
                "ratio {r} out of bounds for q={q}"
            );
        }
    }
    {
        assert_eq!(drc_ratio(0, 0), 1.0);
    }
}
