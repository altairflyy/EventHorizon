use super::Settings;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::COLOR_WINDOW;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const EDIT: i32 = 100;
const APPLY: i32 = 101;
const PRESET: i32 = 110;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
unsafe fn populate(hwnd: HWND, s: &Settings) {
    unsafe {
        if let Ok(t) = toml::to_string_pretty(s) {
            let text = wide(&t.replace("\n", "\r\n"));
            if let Ok(edit) = GetDlgItem(Some(hwnd), EDIT) {
                let _ = SetWindowTextW(edit, PCWSTR(text.as_ptr()));
            }
        }
    }
}
fn preset(n: i32) -> Settings {
    let old = Settings::load();
    let mut s = Settings {
        x: old.x,
        y: old.y,
        locked: old.locked,
        gpu: old.gpu,
        ..Settings::default()
    };
    match n {
        0 => {
            s.particles = 0.;
            s.bloom = 0.;
            s.lens = 0.;
            s.quality = 0.;
        }
        1 => {}
        2 => {
            s.brightness = 1.3;
            s.bloom = 1.4;
            s.color = [1., 0.65, 0.3];
        }
        3 => {
            s.brightness = 1.6;
            s.bloom = 2.;
            s.particles = 1.5;
        }
        4 => {
            s.fps = 10;
            s.quality = 0.;
            s.particles = 0.;
            s.bloom = 0.;
        }
        _ => {}
    }
    s
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_COMMAND => {
                let id = (wp.0 & 0xffff) as i32;
                if id == 102 {
                    startup(hwnd)
                } else if id == 103 {
                    let _ = windows::Win32::UI::Shell::ShellExecuteW(
                        Some(hwnd),
                        w!("open"),
                        w!("control.exe"),
                        w!("desk.cpl,,0"),
                        PCWSTR::null(),
                        SW_SHOWNORMAL,
                    );
                } else if id == 104 {
                    populate(hwnd, &Settings::default());
                } else if id == APPLY {
                    if let Ok(edit) = GetDlgItem(Some(hwnd), EDIT) {
                        let len = GetWindowTextLengthW(edit).max(0) as usize;
                        let mut buf = vec![0u16; len + 1];
                        let n = GetWindowTextW(edit, &mut buf) as usize;
                        match toml::from_str::<Settings>(&String::from_utf16_lossy(&buf[..n])) {
                            Ok(s) => {
                                s.save();
                                let owner = GetWindow(hwnd, GW_OWNER).unwrap_or_default();
                                let _ = PostMessageW(Some(owner), WM_APP + 4, WPARAM(0), LPARAM(0));
                            }
                            Err(e) => {
                                let text = wide(&format!("Configurazione non valida: {e}"));
                                let _ = MessageBoxW(
                                    Some(hwnd),
                                    PCWSTR(text.as_ptr()),
                                    w!("Event Horizon"),
                                    MB_OK | MB_ICONERROR,
                                );
                            }
                        }
                    }
                } else if (PRESET..PRESET + 5).contains(&id) {
                    populate(hwnd, &preset(id - PRESET));
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
pub fn show(owner: HWND) {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = w!("EventHorizonSettings");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH((COLOR_WINDOW.0 + 1) as *mut _),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("Event Horizon - Impostazioni"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            100,
            100,
            720,
            750,
            Some(owner),
            None,
            Some(instance.into()),
            None,
        ) else {
            return;
        };
        let _ = CreateWindowExW(
            WS_EX_CLIENTEDGE,
            w!("EDIT"),
            w!(""),
            WS_CHILD
                | WS_VISIBLE
                | WS_VSCROLL
                | WS_HSCROLL
                | WINDOW_STYLE(
                    (ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_WANTRETURN) as u32,
                ),
            10,
            10,
            680,
            600,
            Some(hwnd),
            Some(HMENU(EDIT as *mut _)),
            Some(instance.into()),
            None,
        );
        for (i, label) in [
            "Minimal",
            "Realistic",
            "Interstellar",
            "Cinematic",
            "Performance",
        ]
        .iter()
        .enumerate()
        {
            let t = wide(label);
            let _ = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                PCWSTR(t.as_ptr()),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                10 + i as i32 * 130,
                620,
                125,
                30,
                Some(hwnd),
                Some(HMENU((PRESET + i as i32) as *mut _)),
                Some(instance.into()),
                None,
            );
        }
        let _ = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            w!("Applica"),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            10,
            660,
            125,
            30,
            Some(hwnd),
            Some(HMENU(APPLY as *mut _)),
            Some(instance.into()),
            None,
        );
        for (i, label) in ["Avvio automatico…", "Icone desktop…", "Predefiniti"]
            .iter()
            .enumerate()
        {
            let t = wide(label);
            let _ = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                PCWSTR(t.as_ptr()),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                145 + i as i32 * 180,
                660,
                175,
                30,
                Some(hwnd),
                Some(HMENU((102 + i) as *mut _)),
                Some(instance.into()),
                None,
            );
        }
        populate(hwnd, &Settings::load());
    }
}

fn startup(h: HWND) {
    use windows::Win32::{Foundation::*, System::Registry::*};
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let value = wide(&format!("\"{}\"", exe.display()));
    // Only change this executable's per-user Run entry after explicit approval.
    unsafe {
        let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let name = w!("EventHorizon");
        let mut old = vec![0u16; 32768];
        let mut len = (old.len() * 2) as u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(old.as_mut_ptr().cast()),
            Some(&mut len),
        );
        let exists = status == ERROR_SUCCESS;
        if (exists && old.get(..len as usize / 2) != Some(value.as_slice()))
            || (!exists && status != ERROR_FILE_NOT_FOUND)
        {
            MessageBoxW(
                Some(h),
                w!("Voce di avvio in uso o non leggibile. Nessuna modifica."),
                w!("Event Horizon"),
                MB_OK,
            );
            return;
        }
        let prompt = if exists {
            w!("Disattivare l’avvio automatico?")
        } else {
            w!("Avviare Event Horizon all’accesso a Windows?")
        };
        if MessageBoxW(
            Some(h),
            prompt,
            w!("Event Horizon"),
            MB_YESNO | MB_DEFBUTTON2,
        ) != IDYES
        {
            return;
        }
        let res = if exists {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key, name)
        } else {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key,
                name,
                REG_SZ.0,
                Some(value.as_ptr().cast()),
                (value.len() * 2) as u32,
            )
        };
        if res != ERROR_SUCCESS {
            MessageBoxW(
                Some(h),
                w!("Impossibile aggiornare la voce di avvio."),
                w!("Event Horizon"),
                MB_ICONERROR,
            );
        }
    }
}
