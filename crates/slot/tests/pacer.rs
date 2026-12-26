mod locked {
    use std::time::{Duration, Instant};

    use slot::pacer::Pacer;

    const PERIOD: Duration = Duration::from_micros(16_667);
    const WORK: Duration = Duration::from_millis(3);
    const MARGIN: Duration = Duration::from_millis(5);

    fn locked(vblank: Instant) -> Pacer {
        let mut p = Pacer::fixed(PERIOD);
        for _ in 0..64 {
            p.swapped_after(WORK, false, PERIOD);
        }
        p.lock_to(vblank);
        p
    }

    fn ms(n: f64) -> Duration {
        Duration::from_secs_f64(n / 1e3)
    }

    #[test]
    fn a_locked_pacer_aims_each_frame_at_its_own_vblank() {
        {
            let v = Instant::now();
            let mut p = locked(v);
            assert_eq!(p.plan(v + ms(2.0)), Some(v + PERIOD - WORK - MARGIN));
        }
        {
            let v = Instant::now();
            let mut p = locked(v);
            let now = v + ms(13.0);
            assert_eq!(p.plan(now), Some(now));
        }
        {
            let v = Instant::now();
            let mut p = locked(v);
            assert_eq!(p.plan(v + ms(14.0)), Some(v + PERIOD * 2 - WORK - MARGIN));
        }
        {
            let v = Instant::now();
            let mut p = locked(v);
            assert_eq!(p.plan(v + ms(2.0)), Some(v + PERIOD - WORK - MARGIN));
            assert_eq!(p.plan(v + ms(12.5)), Some(v + PERIOD * 2 - WORK - MARGIN));
        }
        {
            let v = Instant::now();
            let mut p = locked(v);
            let now = v + PERIOD * 100 + ms(2.0);
            assert_eq!(p.plan(now), Some(v + PERIOD * 101 - WORK - MARGIN));
        }
    }
}
