use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use windows::Win32::Foundation::HWND;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub min: f32,
    pub max: f32,
    pub alpha: f32,
    pub beta: f32,
    pub b0: f32,
    pub n0: f32,
    pub capacity: f32,
    pub sensitivity: f32,
    pub brightness: f32,
    pub rotation: f32,
    pub particles: f32,
    pub bloom: f32,
    pub lens: f32,
    pub refraction: bool,
    pub refraction_strength: f32,
    pub opacity: f32,
    pub quality: f32,
    pub effects: f32,
    pub color: [f32; 3],
    pub gpu: String,
    pub fps: u32,
    pub x: i32,
    pub y: i32,
    pub replace_bin: bool,
    pub locked: bool,
    pub paused: bool,
    pub gaming: bool,
    pub debug: bool,
    pub log_level: u32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            min: 48.,
            max: 512.,
            alpha: 1.,
            beta: 0.25,
            b0: 1_000_000_000.,
            n0: 100.,
            capacity: 0.,
            sensitivity: 1.,
            brightness: 1.,
            rotation: 1.,
            particles: 1.,
            bloom: 1.,
            lens: 1.,
            refraction: true,
            refraction_strength: 1.,
            opacity: 1.,
            quality: 1.,
            effects: 255.,
            color: [1., 0.55, 0.2],
            gpu: "auto".into(),
            fps: 30,
            x: 64,
            y: 64,
            replace_bin: true,
            locked: false,
            paused: false,
            gaming: true,
            debug: false,
            log_level: 1,
        }
    }
}
impl Settings {
    fn path() -> Option<PathBuf> {
        Some(
            std::env::current_exe()
                .ok()?
                .parent()?
                .join("event-horizon.toml"),
        )
    }
    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| toml::from_str::<Self>(&s).ok())
            .map(Self::validated)
            .unwrap_or_default()
    }
    fn validated(mut self) -> Self {
        let d = Self::default();
        macro_rules! clamp {
            ($f:ident,$lo:expr,$hi:expr) => {
                self.$f = if self.$f.is_finite() {
                    self.$f.clamp($lo, $hi)
                } else {
                    d.$f
                };
            };
        }
        clamp!(min, 16., 2048.);
        clamp!(max, self.min, 4096.);
        clamp!(alpha, 0., 100.);
        clamp!(beta, 0., 100.);
        clamp!(b0, 1., 1e15);
        clamp!(n0, 1., 1e9);
        clamp!(capacity, 0., 1e18);
        clamp!(sensitivity, 0., 100.);
        clamp!(brightness, 0., 10.);
        clamp!(rotation, 0., 10.);
        clamp!(particles, 0., 10.);
        clamp!(bloom, 0., 10.);
        clamp!(lens, 0., 10.);
        clamp!(refraction_strength, 0., 3.);
        clamp!(opacity, 0.1, 1.);
        clamp!(quality, 0., 3.);
        clamp!(effects, 0., 65535.);
        for (c, default) in self.color.iter_mut().zip(d.color) {
            *c = if c.is_finite() {
                c.clamp(0., 1.)
            } else {
                default
            };
        }
        self.fps = self.fps.clamp(1, 240);
        self.log_level = self.log_level.min(4);
        let trimmed = self.gpu.trim();
        let mut end = trimmed.len().min(128);
        while !trimmed.is_char_boundary(end) {
            end -= 1;
        }
        self.gpu = if end == 0 {
            d.gpu
        } else {
            trimmed[..end].to_owned()
        };
        self
    }
    pub fn save(&self) {
        if let Err(err) = self.persist() {
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                    None,
                    &windows::core::HSTRING::from(format!("Salvataggio non riuscito: {err}")),
                    windows::core::w!("Event Horizon"),
                    windows::Win32::UI::WindowsAndMessaging::MB_ICONERROR,
                );
            }
        }
    }
    fn persist(&self) -> std::io::Result<()> {
        use std::io::Write;
        let path = Self::path().ok_or(std::io::ErrorKind::NotFound)?;
        let tmp = path.with_extension("toml.tmp");
        let data =
            toml::to_string_pretty(&self.clone().validated()).map_err(std::io::Error::other)?;
        let write_result = (|| -> std::io::Result<()> {
            let mut file = std::fs::File::create(&tmp)?;
            file.write_all(data.as_bytes())?;
            file.sync_all()
        })();
        if let Err(err) = write_result {
            let _ = std::fs::remove_file(&tmp);
            return Err(err);
        }
        if let Err(err) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }
}

#[path = "panel.rs"]
mod panel;
pub fn show(hwnd: HWND) {
    panel::show(hwnd)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let s = Settings::default();
        let text = toml::to_string(&s).unwrap();
        let decoded: Settings = toml::from_str(&text).unwrap();
        assert_eq!(decoded.fps, s.fps);
        assert_eq!(decoded.color, s.color);
    }
    #[test]
    fn invalid_values_are_clamped() {
        let s = Settings {
            min: f32::NAN,
            fps: 0,
            gpu: format!("  {}  ", "x".repeat(300)),
            ..Settings::default()
        };
        let s = s.validated();
        assert!(s.min.is_finite());
        assert_eq!(s.fps, 1);
        assert_eq!(s.gpu.len(), 128);
        assert_eq!(
            Settings {
                gpu: "   ".into(),
                ..Settings::default()
            }
            .validated()
            .gpu,
            "auto"
        );
    }
}
