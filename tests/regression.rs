use event_horizon::{
    model::{Motion, growth},
    settings::Settings,
};
#[test]
fn repeated_fill_restore_empty() {
    let s: Settings = toml::from_str("capacity=1000000000.0\nalpha=1.0").unwrap();
    let mut motion = Motion::default();
    for _ in 0..1000 {
        for stats in [(1000000000, 100), (80000, 1), (0, 0)] {
            motion.target = growth(&s, stats);
            for _ in 0..120 {
                motion.step(0.016, false);
                assert!((0.0..=1.0).contains(&motion.current));
            }
        }
        assert!(motion.current < 0.001);
    }
}
#[test]
fn invalid_toml_and_suspend() {
    assert!(toml::from_str::<Settings>("alpha='wrong'").is_err());
    let s = Settings {
        paused: true,
        ..Settings::default()
    };
    assert_eq!(Motion::default().fps(false, true, &s, 165), 0);
}
