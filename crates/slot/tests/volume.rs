use slot::audio::volume;

#[test]
fn samples_scale_without_clipping_or_amplifying() {
    {
        let mut s = [i16::MIN, -1234, 0, 1234, i16::MAX];
        let before = s;
        volume::apply(&mut s, 100);
        assert_eq!(s, before);
    }
    {
        let mut s = [i16::MIN, -8000, 8000, i16::MAX];
        volume::apply(&mut s, 50);
        assert!(
            s[0] > i16::MIN && s[0] < 0,
            "negative peak inverted or clipped"
        );
        assert!(
            s[3] < i16::MAX && s[3] > 0,
            "positive peak inverted or clipped"
        );
        assert!(s[2] < 8000 && s[2] > 0);
        assert_eq!(s[1], -s[2], "the curve is not symmetric");
    }
    {
        assert_eq!(volume::gain(200), volume::gain(100));
    }
}
