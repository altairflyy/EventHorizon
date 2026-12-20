//! Per-user shell presentation only. Never change the bin's verbs or contents.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::PathBuf,
};
use windows::{
    Win32::{
        Foundation::*,
        System::{Pipes::GetNamedPipeServerProcessId, Registry::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::HSTRING,
};
const ICON: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\DefaultIcon";
const HIDE: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";
const BIN: &str = "{645FF040-5081-101B-9F08-00AA002F954E}";
const FIELDS: [(&str, &str); 4] = [(ICON, "empty"), (ICON, "full"), (ICON, ""), (HIDE, BIN)];

#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
struct Value {
    kind: u32,
    data: Vec<u8>,
}
impl Value {
    fn icon(path: &std::path::Path) -> Self {
        let s = format!("{},0\0", path.display());
        Self {
            kind: REG_SZ.0,
            data: s.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        }
    }
}
#[derive(Serialize, Deserialize)]
struct Change {
    before: Option<Value>,
    ours: Value,
}

fn read(i: usize) -> io::Result<Option<Value>> {
    let (key, name) = FIELDS[i];
    let mut data = vec![0u8; 65536];
    let mut len = data.len() as u32;
    let mut kind = REG_VALUE_TYPE::default();
    // Preserve the original value type and unexpanded REG_EXPAND_SZ bytes.
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_ANY | RRF_NOEXPAND,
            Some(&mut kind),
            Some(data.as_mut_ptr().cast()),
            Some(&mut len),
        )
    };
    if rc == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if rc != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(rc.0 as i32));
    }
    data.truncate(len as usize);
    Ok(Some(Value { kind: kind.0, data }))
}
fn write(i: usize, v: Option<&Value>) -> io::Result<()> {
    let (key, name) = FIELDS[i];
    let key = HSTRING::from(key);
    let name = HSTRING::from(name);
    // Data remains borrowed through the synchronous registry call.
    let rc = unsafe {
        match v {
            Some(v) => RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &key,
                &name,
                v.kind,
                Some(v.data.as_ptr().cast()),
                v.data.len() as u32,
            ),
            None => RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &name),
        }
    };
    if rc == ERROR_SUCCESS || (v.is_none() && rc == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(rc.0 as i32))
    }
}

#[derive(Serialize, Deserialize)]
struct Journal {
    changes: [Change; 4],
}
pub struct Desktop {
    journal: PathBuf,
    changes: [Change; 4],
}
impl Desktop {
    pub fn recover() -> io::Result<PathBuf> {
        let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?)
            .join("EventHorizon");
        fs::create_dir_all(&dir)?;
        let journal = dir.join("restore.toml");
        if journal.try_exists()? {
            let pending: Journal =
                toml::from_str(&fs::read_to_string(&journal)?).map_err(io::Error::other)?;
            let mut stale = Self {
                journal: journal.clone(),
                changes: pending.changes,
            };
            stale.restore()?;
        }
        Ok(dir)
    }
    pub fn install() -> io::Result<Self> {
        let dir = Self::recover()?;
        let journal = dir.join("restore.toml");
        let empty = dir.join("empty.ico");
        let full = dir.join("full.ico");
        fs::write(&empty, include_bytes!("../assets/empty.ico"))?;
        fs::write(&full, include_bytes!("../assets/full.ico"))?;
        let desired = [
            Value::icon(&empty),
            Value::icon(&full),
            Value::icon(&empty),
            Value {
                kind: REG_DWORD.0,
                data: 1u32.to_le_bytes().to_vec(),
            },
        ];
        let changes = desired
            .into_iter()
            .enumerate()
            .map(|(i, ours)| {
                Ok(Change {
                    before: read(i)?,
                    ours,
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        let saved = Journal {
            changes: changes.try_into().map_err(|_| io::ErrorKind::InvalidData)?,
        };
        let data = toml::to_string(&saved).map_err(io::Error::other)?;
        let tmp = dir.join(format!("pending-{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&tmp)?;
        file.write_all(data.as_bytes())?;
        file.sync_all()?;
        drop(file);
        // Publish only a fully written recovery record, without replacing an existing one.
        let link = fs::hard_link(&tmp, &journal);
        let _ = fs::remove_file(&tmp);
        link?;
        let guard = Self {
            journal,
            changes: saved.changes,
        };
        for (i, c) in guard.changes.iter().enumerate() {
            write(i, Some(&c.ours))?;
        }
        refresh();
        Ok(guard)
    }
    fn restore(&mut self) -> io::Result<()> {
        if self.journal.as_os_str().is_empty() {
            return Ok(());
        }
        let mut failure = None;
        for (i, c) in self.changes.iter().enumerate().rev() {
            let outcome = read(i).and_then(|current| {
                if current.as_ref() == Some(&c.ours) {
                    write(i, c.before.as_ref())?;
                }
                Ok(())
            });
            if let Err(e) = outcome {
                failure = Some(e);
            }
        }
        refresh();
        if let Some(e) = failure {
            return Err(e);
        }
        fs::remove_file(&self.journal)?;
        self.journal.clear();
        Ok(())
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

fn refresh() {
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    let Some(cover) = (unsafe { super::cover() }) else {
        return;
    };
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(cover, Some(&mut pid));
    }
    if pid == 0 {
        return;
    }
    if let Err(e) = refresh_dock(pid) {
        eprintln!("RustyFiles: {e}");
    }
}

fn parse_dock_size(settings: &str) -> io::Result<Option<u32>> {
    let Some(raw) = settings
        .lines()
        .find_map(|s| s.trim_start().strip_prefix("dock_size = "))
    else {
        return Ok(None);
    };
    let clean = raw
        .split('#')
        .next()
        .unwrap_or(raw)
        .trim()
        .trim_matches('"');
    let size = match clean {
        "small" => 850,
        "medium" => 1000,
        "large" => 1200,
        "xlarge" => 1400,
        n => (n.parse::<f32>().map_err(io::Error::other)? * 1000.).round() as u32,
    };
    if (500..=1500).contains(&size) {
        Ok(Some(size))
    } else {
        Ok(None)
    }
}

// RustyFiles caches the bin until a state or scale change. Its live size
// protocol reloads the images without editing settings or restarting the host.
fn refresh_dock(pid: u32) -> io::Result<()> {
    let dir = PathBuf::from(std::env::var_os("APPDATA").ok_or(io::ErrorKind::NotFound)?);
    let settings = fs::read_to_string(dir.join(r"rustyfiles\settings.toml"))?;
    let Some(size) = parse_dock_size(&settings)? else {
        return Ok(());
    };
    let user = std::env::var("USERNAME").map_err(io::Error::other)?;
    if user.is_empty() || user.contains(['\\', '/', '\0']) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let path = format!(r"\\.\pipe\rustyfiles-dock-{user}");
    let send = |value: u32| -> io::Result<()> {
        let mut pipe = fs::OpenOptions::new()
            .write(true)
            .security_qos_flags(0x00010000)
            .open(&path)?;
        let mut server = 0;
        // Verify this pipe belongs to the process owning the marked desktop.
        unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &mut server) }
            .map_err(io::Error::other)?;
        if server != pid {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        pipe.write_all(format!("size {stamp} {value} 1\n").as_bytes())
    };
    send(if size < 1490 { size + 3 } else { size - 3 })?;
    for _ in 0..5 {
        std::thread::sleep(std::time::Duration::from_millis(55));
        if send(size).is_ok() {
            return Ok(());
        }
    }
    Err(io::ErrorKind::BrokenPipe.into())
}

#[test]
fn parses_dock_sizes_safely() {
    assert_eq!(parse_dock_size("dock_size = \"small\"").unwrap(), Some(850));
    assert_eq!(
        parse_dock_size("dock_size = 1.25 # custom").unwrap(),
        Some(1250)
    );
    assert_eq!(parse_dock_size("dock_size = 0.2").unwrap(), None);
    assert_eq!(parse_dock_size("unrelated = 1").unwrap(), None);
}

#[test]
fn journal_roundtrip() {
    let entries = std::array::from_fn(|i| Change {
        before: (i != 3).then_some(Value {
            kind: REG_EXPAND_SZ.0,
            data: vec![37, 0, 0, 0],
        }),
        ours: Value::icon(std::path::Path::new("C:/cartella α/full.ico")),
    });
    let saved = Journal { changes: entries };
    let decoded: Journal = toml::from_str(&toml::to_string(&saved).unwrap()).unwrap();
    for (before, after) in saved.changes.iter().zip(decoded.changes) {
        assert_eq!(before.before, after.before);
        assert_eq!(before.ours, after.ours);
    }
}
