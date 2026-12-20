use crate::settings::Settings;
/// Interpolate the reference diameters in log-mass space.
pub fn growth(s: &Settings, (bytes, count): (u64, u64)) -> f32 {
    let b = bytes as f64;
    let x = if s.capacity > 0. {
        1000. * b / s.capacity as f64
    } else {
        b / s.b0 as f64
    };
    let m = (s.alpha as f64 * x.ln_1p() + s.beta as f64 * (count as f64 / s.n0 as f64).ln_1p())
        * s.sensitivity as f64;
    let (mut prev, mut base) = (0., 48.);
    for (gb, px) in [
        (0.1_f64, 64.),
        (1., 96.),
        (10., 144.),
        (50., 192.),
        (100., 256.),
        (500., 384.),
        (1000., 512.),
    ] {
        let end = gb.ln_1p();
        if m <= end {
            return ((base + (px - base) * (m - prev) / (end - prev) - 48.) / 464.) as f32;
        }
        prev = end;
        base = px;
    }
    1.
}
#[derive(Default)]
pub struct Motion {
    pub current: f32,
    pub target: f32,
    pub burst: f32,
    pub hover: f32,
    pub time: f32,
}
impl Motion {
    pub fn step(&mut self, dt: f32, active: bool) {
        let t = dt.clamp(0., 0.25);
        self.time = (self.time + t) % 3600.;
        self.current += (self.target - self.current) * (1. - (-4. * t).exp());
        self.hover += ((active as u8 as f32) - self.hover) * (1. - (-10. * t).exp());
        self.burst *= (-2.2 * t).exp();
    }
    pub fn fps(&self, stopped: bool, active: bool, s: &Settings, hz: u32) -> u32 {
        if stopped || s.paused {
            return 0;
        }
        let cap = if s.gpu == "eco" { 15 } else { hz };
        cap.min(if self.burst.abs() > 0.05 {
            hz
        } else if active {
            60
        } else if (self.target - self.current).abs() > 0.001 || self.hover > 0.01 {
            s.fps
        } else {
            s.fps.min(8)
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference() {
        let s = Settings::default();
        for (b, d) in [
            (0, 48),
            (100000000, 64),
            (1000000000, 96),
            (1000000000000, 512),
        ] {
            assert_eq!((48. + 464. * growth(&s, (b, 0))).round() as i32, d)
        }
    }
    #[test]
    fn monotone() {
        let mut s = Settings::default();
        for cap in [0., 1e12] {
            s.capacity = cap;
            let mut prev = 0.;
            for i in 0..100000u64 {
                let v = growth(&s, (i * i, i));
                assert!(v >= prev && v <= 1.);
                prev = v;
            }
            assert_eq!(growth(&s, (u64::MAX, u64::MAX)), 1.)
        }
    }
    #[test]
    fn pacing() {
        let s = Settings::default();
        let mut m = Motion::default();
        assert_eq!(m.fps(false, false, &s, 165), 8);
        m.burst = 1.;
        m.target = 1.;
        assert_eq!(m.fps(true, true, &s, 165), 0);
        assert_eq!(m.fps(false, false, &s, 165), 165);
        for _ in 0..300 {
            m.step(0.016, false)
        }
        assert!((1. - m.current) < 0.001);
        assert_eq!(m.fps(false, true, &s, 50), 50)
    }
}
