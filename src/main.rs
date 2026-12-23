#![windows_subsystem = "windows"]
// All Win32 callbacks run on the OLE STA. Forward work to the outer message
// loop so modal Shell calls cannot reenter an outstanding mutable borrow.
#![allow(unsafe_op_in_unsafe_fn)]
mod desktop;
use event_horizon::{
    model::*,
    renderer::Renderer,
    settings::{self, Settings},
    shell,
};
use std::{cell::Cell, collections::VecDeque, io::Write, time::Instant};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{LibraryLoader::*, Ole::*, Power::*, RemoteDesktop::*, SystemServices::*},
        UI::{Accessibility::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Result, w},
};
thread_local! {
    static GRAB: Cell<Option<(i32, i32, bool)>> = const { Cell::new(None) };
    static WINDOW: Cell<HWND> = Cell::default();
    static LOCKED: Cell<bool> = const { Cell::new(false) };
    static HOVERING: Cell<bool> = const { Cell::new(false) };
    static CHECK_QUEUED: Cell<bool> = const { Cell::new(false) };
    static MOVE_QUEUED: Cell<bool> = const { Cell::new(false) };
    static DROP_PENDING: Cell<bool> = const { Cell::new(false) };
    static TASK: Cell<u32> = const { Cell::new(0) };
}
const CHECK: u32 = WM_APP + 10;
const MOVED: u32 = WM_APP + 11;
const DRAG_EVENT: u32 = WM_APP + 12;
const DESKTOP_GRAB: u32 = WM_APP + 13;
const CHANGE: u32 = WM_APP + 1;
const SHELL_PROGMAN: [u16; 7] = [
    b'P' as u16,
    b'r' as u16,
    b'o' as u16,
    b'g' as u16,
    b'm' as u16,
    b'a' as u16,
    b'n' as u16,
];
const SHELL_WORKERW: [u16; 7] = [
    b'W' as u16,
    b'o' as u16,
    b'r' as u16,
    b'k' as u16,
    b'e' as u16,
    b'r' as u16,
    b'W' as u16,
];
const SHELL_TRAYWND: [u16; 13] = [
    b'S' as u16,
    b'h' as u16,
    b'e' as u16,
    b'l' as u16,
    b'l' as u16,
    b'_' as u16,
    b'T' as u16,
    b'r' as u16,
    b'a' as u16,
    b'y' as u16,
    b'W' as u16,
    b'n' as u16,
    b'd' as u16,
];
fn is_shell_class(name: &[u16]) -> bool {
    name == SHELL_PROGMAN || name == SHELL_WORKERW || name == SHELL_TRAYWND
}
unsafe fn post(h: HWND, id: u32, v: usize) {
    let _ = PostMessageW(Some(h), id, WPARAM(v), LPARAM(0));
}
unsafe extern "system" fn visibility(
    _: HWINEVENTHOOK,
    event: u32,
    h: HWND,
    obj: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let target = WINDOW.get();
    if target.is_invalid() || obj != 0 || h.is_invalid() || h == target {
        return;
    }
    // RustyFiles checks WindowFromPoint while dragging. Restore our layer
    // before it decides whether to hand the gesture to OLE.
    if matches!(event, EVENT_SYSTEM_CAPTURESTART | EVENT_SYSTEM_CAPTUREEND) {
        let root = GetAncestor(h, GA_ROOT);
        if !root.is_invalid() && !GetPropW(root, w!("rustyfiles.DesktopCover")).is_invalid() {
            post(
                target,
                DESKTOP_GRAB,
                (event == EVENT_SYSTEM_CAPTURESTART) as usize,
            );
        }
        return;
    }
    if GetAncestor(h, GA_ROOT) == h {
        if !GetPropW(h, w!("rustyfiles.DesktopCover")).is_invalid() {
            post(target, CHECK, 0);
        } else if !CHECK_QUEUED.replace(true) {
            SetTimer(Some(target), 2, 120, None);
        }
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        CHANGE => {
            SetTimer(Some(h), 3, 200, None);
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as _),
        WM_MOUSEMOVE => {
            if let Some((dx, dy, moved)) = GRAB.get() {
                let mut p = POINT::default();
                let mut rect = RECT::default();
                if GetCursorPos(&mut p).is_ok() && GetWindowRect(h, &mut rect).is_ok() {
                    let (x, y) = (p.x - dx, p.y - dy);
                    if moved || (x - rect.left).abs() > 3 || (y - rect.top).abs() > 3 {
                        GRAB.set(Some((dx, dy, true)));
                        let _ = SetWindowPos(
                            h,
                            Some(HWND_TOP),
                            x,
                            y,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOACTIVATE,
                        );
                        if !MOVE_QUEUED.replace(true) {
                            post(h, MOVED, 0);
                        }
                    }
                }
                return LRESULT(0);
            }
            if !HOVERING.replace(true) {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    ..Default::default()
                };
                let _ = TrackMouseEvent(&mut t);
                post(h, WM_APP + 5, 1);
            }
        }
        0x02a3 => {
            if HOVERING.replace(false) {
                post(h, WM_APP + 5, 0);
            }
        }
        WM_LBUTTONDBLCLK => post(h, WM_APP + 6, 1),
        WM_LBUTTONDOWN if !LOCKED.get() => {
            let mut p = POINT::default();
            let mut rect = RECT::default();
            if GetCursorPos(&mut p).is_ok() && GetWindowRect(h, &mut rect).is_ok() {
                // Foreground ownership keeps capture across the circular window boundary.
                let _ = SetForegroundWindow(h);
                SetCapture(h);
                GRAB.set(Some((p.x - rect.left, p.y - rect.top, false)));
                if !HOVERING.replace(true) {
                    post(h, WM_APP + 5, 1);
                }
            }
        }
        WM_CAPTURECHANGED | WM_CANCELMODE | WM_LBUTTONUP => {
            if let Some((_, _, moved)) = GRAB.take() {
                if moved {
                    DROP_PENDING.set(true);
                }
                if GetCapture() == h {
                    let _ = ReleaseCapture();
                }
                if moved {
                    post(h, WM_APP + 7, 0);
                } else {
                    desktop_layer(h);
                }
                HOVERING.set(false);
                post(h, WM_APP + 5, 0);
            }
        }
        WM_RBUTTONUP | WM_CONTEXTMENU => post(h, WM_APP + 6, 0),
        WM_DISPLAYCHANGE | WM_DPICHANGED => post(h, WM_APP + 8, 0),
        WM_WTSSESSION_CHANGE => match w.0 {
            7 => post(h, CHECK, 1),
            8 => post(h, CHECK, 2),
            _ => {}
        },
        WM_POWERBROADCAST => {
            match w.0 {
                4 => post(h, CHECK, 3),
                7 | 18 => post(h, CHECK, 4),
                0x8013 if l.0 != 0 => {
                    // POWERBROADCAST_SETTING from the registered console display notification.
                    let p = l.0 as *const POWERBROADCAST_SETTING;
                    if (*p).PowerSetting == GUID_CONSOLE_DISPLAY_STATE && (*p).DataLength >= 4 {
                        post(h, CHECK, if (*p).Data[0] == 0 { 5 } else { 6 });
                    }
                }
                _ => {}
            }
            return LRESULT(1);
        }
        WM_CLOSE => PostQuitMessage(0),
        _ if m == TASK.get() && m != 0 => post(h, WM_APP + 9, 0),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
unsafe fn menu(h: HWND, s: &Settings) -> Result<usize> {
    let m = CreatePopupMenu()?;
    for (i, t) in [
        "Open Recycle Bin",
        "Empty Recycle Bin…",
        "Properties",
        "Event Horizon Settings",
        "Lock Position",
        "Pause Animations",
        "Export Diagnostics",
        "Exit",
    ]
    .iter()
    .enumerate()
    {
        let flags = if (i == 4 && s.locked) || (i == 5 && s.paused) {
            MF_CHECKED
        } else {
            MF_STRING
        };
        AppendMenuW(m, flags, i + 1, &HSTRING::from(*t))?;
    }
    let mut p = POINT::default();
    GetCursorPos(&mut p)?;
    let _ = SetForegroundWindow(h);
    let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, h, None).0;
    DestroyMenu(m)?;
    Ok(n as usize)
}
// A RustyFiles desktop is a normal top-level window. Place only our own
// HWND immediately above the marked cover, below application windows.
unsafe fn cover() -> Option<HWND> {
    let mut after = None;
    while let Ok(a) = FindWindowExW(None, after, w!("Zed::Window"), None) {
        if IsWindowVisible(a).as_bool() && !GetPropW(a, w!("rustyfiles.DesktopCover")).is_invalid()
        {
            return Some(a);
        }
        after = Some(a);
    }
    None
}
unsafe fn desktop_anchor() -> Option<HWND> {
    let mut next = GetTopWindow(None).ok();
    for _ in 0..1024 {
        let a = next?;
        next = GetWindow(a, GW_HWNDNEXT).ok();
        if !IsWindowVisible(a).as_bool() || IsIconic(a).as_bool() {
            continue;
        }
        if !GetPropW(a, w!("rustyfiles.DesktopCover")).is_invalid() {
            return Some(a);
        }
        let mut class = [0; 64];
        let n = GetClassNameW(a, &mut class) as usize;
        let name = &class[..n];
        if name == SHELL_PROGMAN
            || (name == SHELL_WORKERW
                && FindWindowExW(Some(a), None, w!("SHELLDLL_DefView"), None).is_ok())
        {
            return Some(a);
        }
    }
    None
}
unsafe fn desktop_layer(h: HWND) {
    if GRAB.get().is_some() {
        return;
    }
    // During a shell restart there may be no desktop yet. HWND_BOTTOM
    // can bury the widget behind the wallpaper until the next restart.
    let after = if let Some(c) = desktop_anchor() {
        let prev = GetWindow(c, GW_HWNDPREV).unwrap_or(HWND_TOP);
        if prev == h {
            return;
        }
        if !prev.is_invalid() && GetWindowLongW(prev, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 {
            HWND_TOP
        } else {
            prev
        }
    } else {
        return;
    };
    let _ = SetWindowPos(
        h,
        Some(after),
        0,
        0,
        0,
        0,
        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER,
    );
}
unsafe fn position(h: HWND, s: &Settings, size: i32) -> Result<u32> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as _;
    let mon = MonitorFromPoint(POINT { x: s.x, y: s.y }, MONITOR_DEFAULTTONEAREST);
    GetMonitorInfoW(mon, &mut info.monitorInfo).ok()?;
    let r = info.monitorInfo.rcWork;
    let x = s.x.clamp(r.left, (r.right - size).max(r.left));
    let y = s.y.clamp(r.top, (r.bottom - size).max(r.top));
    let mut before = RECT::default();
    GetWindowRect(h, &mut before)?;
    let initial = !IsWindowVisible(h).as_bool();
    let resized = before.right - before.left != size;
    let flags = if initial {
        SWP_SHOWWINDOW
    } else if resized {
        SWP_NOZORDER
    } else {
        SWP_NOSIZE
    };
    SetWindowPos(
        h,
        None,
        x,
        y,
        size,
        size,
        SWP_NOACTIVATE | SWP_NOZORDER | flags,
    )?;
    if initial || !resized {
        desktop_layer(h);
    }
    if initial || resized {
        let region = CreateEllipticRgn(0, 0, size + 1, size + 1);
        if SetWindowRgn(h, Some(region), false) == 0 {
            let _ = DeleteObject(region.into());
        }
    }
    let mut mode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as _,
        ..Default::default()
    };
    let _ = EnumDisplaySettingsW(
        windows::core::PCWSTR(info.szDevice.as_ptr()),
        ENUM_CURRENT_SETTINGS,
        &mut mode,
    );
    Ok(if mode.dmDisplayFrequency > 1 {
        mode.dmDisplayFrequency
    } else {
        60
    })
}
unsafe fn covered(h: HWND, gaming: bool) -> bool {
    let mut r = RECT::default();
    if GetWindowRect(h, &mut r).is_err() {
        return false;
    }
    let mut next = h;
    for _ in 0..1024 {
        let Ok(a) = GetWindow(next, GW_HWNDPREV) else {
            break;
        };
        next = a;
        if !IsWindowVisible(a).as_bool()
            || IsIconic(a).as_bool()
            || !GetPropW(a, w!("rustyfiles.DesktopCover")).is_invalid()
        {
            continue;
        }
        let mut b = RECT::default();
        if GetWindowRect(a, &mut b).is_err()
            || b.left > r.left
            || b.top > r.top
            || b.right < r.right
            || b.bottom < r.bottom
        {
            continue;
        }
        let mut class = [0; 64];
        let n = GetClassNameW(a, &mut class);
        if n > 0 && is_shell_class(&class[..n as usize]) {
            continue;
        }
        let mut cloak = 0u32;
        let _ = DwmGetWindowAttribute(a, DWMWA_CLOAKED, (&mut cloak as *mut u32).cast(), 4);
        if cloak == 0
            && (GetWindowLongW(a, GWL_EXSTYLE) as u32 & (WS_EX_TRANSPARENT | WS_EX_LAYERED).0 == 0
                || gaming && a == GetForegroundWindow())
        {
            return true;
        }
    }
    false
}
fn directory() -> std::path::PathBuf {
    std::env::current_exe()
        .unwrap_or_default()
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .to_owned()
}
#[derive(Default)]
struct Log {
    events: VecDeque<String>,
    times: VecDeque<u128>,
    frames: u64,
    id: u64,
    level: u32,
}
impl Log {
    fn add(&mut self, msg: String) {
        if self.level == 0 {
            return;
        }
        self.id += 1;
        let line = format!(
            "utc_ms={} id={} frames={} {}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            self.id,
            self.frames,
            msg
        );
        if self.events.len() == 128 {
            self.events.pop_front();
        }
        self.events.push_back(line.clone());
        let path = directory().join("horizon.log");
        if path.metadata().is_ok_and(|m| m.len() > 512000) {
            let _ = std::fs::rename(&path, path.with_extension("old.log"));
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(f, "{line}");
        }
    }
    fn summary(&mut self) {
        let mut t: Vec<_> = self.times.iter().copied().collect();
        t.sort_unstable();
        if !t.is_empty() {
            let p = |i: usize| t[(t.len() - 1) * i / 100];
            self.add(format!("draw_us p50={} p95={} p99={}", p(50), p(95), p(99)));
        }
    }
}
fn notice(t: &str) {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(t),
            w!("Event Horizon"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
unsafe fn run() -> Result<()> {
    let start = Instant::now();
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    OleInitialize(None)?;
    let class = w!("EventHorizon.Native");
    let configure = std::env::args().any(|a| a == "--settings");
    if let Ok(existing) = FindWindowW(class, None) {
        if configure {
            post(existing, WM_APP + 10, 99);
        }
        return Ok(());
    }
    if std::env::args().any(|a| a == "--restore-icons") {
        if let Err(e) = desktop::Desktop::recover() {
            notice(&format!("Failed to restore icons: {e}"));
        }
        return Ok(());
    }
    let instance = GetModuleHandleW(None)?;
    TASK.set(RegisterWindowMessageW(w!("TaskbarCreated")));
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(proc),
        style: CS_DBLCLKS,
        hInstance: instance.into(),
        lpszClassName: class,
        hCursor: LoadCursorW(None, IDC_HAND)?,
        ..Default::default()
    });
    let h = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
        class,
        w!("Event Horizon"),
        WS_POPUP,
        0,
        0,
        48,
        48,
        None,
        None,
        Some(instance.into()),
        None,
    )?;
    WINDOW.set(h);
    let mut s = Settings::load();
    LOCKED.set(s.locked);
    if !directory().join("event-horizon.toml").exists() {
        s.save();
    }
    let mut log = Log {
        level: s.log_level,
        ..Default::default()
    };
    let mut guard = shell::register(h)?;
    let mut stats = shell::query()?;
    let mut motion = Motion {
        current: growth(&s, stats),
        target: growth(&s, stats),
        ..Default::default()
    };
    let mut hz = position(h, &s, 48)?;
    let mut gpu = Renderer::new(h, &s.gpu).or_else(|_| Renderer::new(h, "auto"))?;
    let _ = SetWindowDisplayAffinity(
        h,
        if s.refraction {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        },
    );
    log.add(format!(
        "backend=D3D11 gpu={:?} stats={stats:?} init_ms={}",
        gpu.name,
        start.elapsed().as_millis()
    ));
    let power = RegisterPowerSettingNotification(
        HANDLE(h.0),
        &GUID_CONSOLE_DISPLAY_STATE,
        DEVICE_NOTIFY_WINDOW_HANDLE,
    )
    .ok();
    let _ = WTSRegisterSessionNotification(h, 0);
    let hooks = [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_SYSTEM_CAPTURESTART, EVENT_SYSTEM_CAPTUREEND),
        (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        (EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE),
    ]
    .map(|(a, b)| {
        SetWinEventHook(
            a,
            b,
            None,
            Some(visibility),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    });
    let (mut blocked, mut hidden, mut hover, mut drag, mut size, mut needs_resize, mut fps) =
        (0u32, false, false, false, 0, true, u32::MAX);
    let mut attraction = Attraction::default();
    let mut last = Instant::now();
    let mut last_capture: Option<Instant> = None;
    let mut last_capture_rect = (i32::MIN, i32::MIN, 0i32);
    let mut last_dupl_state: Option<bool> = None;
    let mut was_stopped = false;
    let mut msg = MSG::default();
    post(h, CHECK, 0);
    if configure {
        settings::show(h);
    }
    let sample = std::env::args().any(|a| a == "--preview");
    let _desktop = if s.replace_bin && std::env::args().skip(1).all(|a| a == "--settings") {
        match desktop::Desktop::install() {
            Ok(guard) => {
                log.add("desktop_icons=installed".into());
                Some(guard)
            }
            Err(e) => {
                log.add(format!("desktop_icons_error={e}"));
                None
            }
        }
    } else {
        None
    };
    let force = std::env::args().any(|a| a == "--bench-visible");
    log.add(format!("force_render={force}"));
    if force || std::env::args().any(|a| a == "--benchmark") {
        SetTimer(Some(h), 4, 15000, None);
    }
    loop {
        let got = GetMessageW(&mut msg, None, 0, 0);
        if got.0 <= 0 {
            break;
        }
        let m = msg.message;
        let v = msg.wParam.0;
        if msg.hwnd != h || !(m == WM_TIMER || (CHANGE..=DESKTOP_GRAB).contains(&m)) {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            continue;
        }
        let mut redraw = false;
        match (m, v) {
            (WM_TIMER, 4) => break,
            (DRAG_EVENT, _) => {
                log.add(format!("ole phase={} detail={:#x}", v, msg.lParam.0));
                if v == 1 {
                    post(h, CHECK, 0);
                }
                continue;
            }
            (DESKTOP_GRAB, _) => {
                desktop_layer(h);
                post(h, CHECK, 0);
                if log.level >= 2 {
                    log.add(format!("desktop_capture={v}"));
                }
                continue;
            }
            (CHANGE, _) => {
                SetTimer(Some(h), 3, 200, None);
                continue;
            }
            (WM_TIMER, 3) => {
                let _ = KillTimer(Some(h), 3);
                match shell::query() {
                    Ok(new) if new != stats => {
                        motion.burst = if new > stats { 1. } else { -1. };
                        stats = new;
                        motion.target = growth(&s, new);
                        log.add(format!(
                            "shell stats={stats:?} target={} burst={}",
                            motion.target, motion.burst
                        ));
                        redraw = true;
                    }
                    Err(e) => log.add(format!("query_error={:?}", e.code())),
                    _ => {}
                }
            }
            (WM_TIMER, 2) | (CHECK, _) => {
                let _ = KillTimer(Some(h), 2);
                CHECK_QUEUED.set(false);
                if m == CHECK && v == 99 {
                    settings::show(h);
                }
                if m == CHECK && (1..=6).contains(&v) {
                    let bit = 1 << ((v - 1) / 2);
                    if v % 2 == 1 {
                        blocked |= bit
                    } else {
                        blocked &= !bit;
                        post(h, CHANGE, 0);
                    }
                }
                desktop_layer(h);
                let was_hidden = hidden;
                hidden = !force && GRAB.get().is_none() && covered(h, s.gaming);
                if was_hidden != hidden {
                    if hidden {
                        // Some shells reorder windows without a foreground event.
                        SetTimer(Some(h), 5, 1500, None);
                    } else {
                        let _ = KillTimer(Some(h), 5);
                    }
                }
                redraw = size == 0 || (was_hidden && !hidden) || (fps == 0 && !s.paused);
            }
            (WM_TIMER, 1) => redraw = true,
            (WM_TIMER, 5) => {
                post(h, CHECK, 0);
                continue;
            }
            (WM_TIMER, _) => continue,
            _ => match m - WM_APP {
                2 => {
                    let accepted = v != 0;
                    if accepted {
                        let packed = msg.lParam.0 as u64;
                        let mut pt = POINT {
                            x: packed as i32,
                            y: (packed >> 32) as i32,
                        };
                        if ScreenToClient(h, &mut pt).as_bool() {
                            let scale = 2. / size.max(1) as f32;
                            attraction.aim([pt.x as f32 * scale - 1., 1. - pt.y as f32 * scale]);
                        }
                    }
                    if drag != accepted {
                        log.add(format!("ole accepted={accepted}"));
                        redraw = true;
                        drag = accepted;
                    }
                }
                3 => {
                    if v > 0 {
                        attraction.capture = 1.;
                        redraw = true;
                    }
                    log.add(format!("drop confirmed={v} remaining={}", msg.lParam.0));
                    post(h, CHANGE, 0);
                    if msg.lParam.0 != 0 {
                        notice(&format!(
                            "Moved and verified: {v}. Unconfirmed or unprocessed: {}. Check the Recycle Bin.",
                            msg.lParam.0
                        ));
                    }
                }
                4 => {
                    let new = Settings::load();
                    if new.gpu != s.gpu {
                        drop(gpu);
                        gpu = Renderer::new(h, &new.gpu).or_else(|_| Renderer::new(h, "auto"))?;
                    }
                    s = new;
                    let _ = SetWindowDisplayAffinity(
                        h,
                        if s.refraction {
                            WDA_EXCLUDEFROMCAPTURE
                        } else {
                            WDA_NONE
                        },
                    );
                    if !s.refraction {
                        gpu.clear_backdrop();
                    }
                    last_capture = None;
                    LOCKED.set(s.locked);
                    log.level = s.log_level;
                    motion.target = growth(&s, stats);
                    needs_resize = true;
                    redraw = true;
                    post(h, CHECK, 0);
                }
                5 => {
                    hover = v != 0;
                    if hover && hidden {
                        post(h, CHECK, 0);
                    }
                }
                6 => {
                    let cmd = if v == 0 { menu(h, &s)? } else { 1 };
                    let op = match cmd {
                        1 => shell::open(),
                        2 => shell::empty(),
                        3 => shell::properties(),
                        4 => {
                            settings::show(h);
                            Ok(())
                        }
                        5 | 6 => {
                            if cmd == 5 {
                                s.locked = !s.locked;
                                LOCKED.set(s.locked)
                            } else {
                                s.paused = !s.paused;
                            }
                            s.save();
                            Ok(())
                        }
                        7 => {
                            log.summary();
                            let path = directory().join("diagnostic.txt");
                            if std::fs::write(
                                &path,
                                format!(
                                    "size={size} fps={fps} stats={stats:?} mass={} hz={hz}\n{}",
                                    motion.current,
                                    log.events.make_contiguous().join("\n")
                                ),
                            )
                            .is_ok()
                            {
                                notice("Saved diagnostic.txt next to the executable.")
                            }
                            Ok(())
                        }
                        8 => break,
                        _ => Ok(()),
                    };
                    if let Err(e) = op {
                        notice(&format!("Operation failed ({:?})", e.code()));
                    }
                    post(h, CHECK, 0);
                }
                7 => {
                    DROP_PENDING.set(false);
                    let mut r = RECT::default();
                    GetWindowRect(h, &mut r)?;
                    s.x = r.left;
                    s.y = r.top;
                    hz = position(h, &s, size.max(1))?;
                    GetWindowRect(h, &mut r)?;
                    s.x = r.left;
                    s.y = r.top;
                    s.save();
                    log.add(format!("move_end x={} y={}", s.x, s.y));
                    redraw = true;
                    SetTimer(Some(h), 2, 90, None);
                    post(h, CHECK, 0);
                }
                8 => {
                    needs_resize = true;
                    redraw = true;
                    post(h, CHECK, 0);
                }
                9 => {
                    if let Err(e) = guard.refresh_notifications() {
                        log.add(format!("shell_subscription_error={:?}", e.code()));
                    }
                    post(h, CHANGE, 0);
                    post(h, CHECK, 0);
                    needs_resize = true;
                    redraw = true;
                    log.add("explorer_restart".into());
                }
                11 => {
                    MOVE_QUEUED.set(false);
                    redraw = true;
                }
                _ => continue,
            },
        }
        let moving = GRAB.get().is_some() || DROP_PENDING.get();
        let stopped = (hidden && !moving) || blocked != 0;
        if stopped && !was_stopped {
            gpu.clear_backdrop();
            last_dupl_state = None;
            gpu.trim();
        }
        was_stopped = stopped;
        if (!stopped && redraw) || sample || (size == 0 && log.frames == 0) {
            let now = Instant::now();
            let dt = (now - last).as_secs_f32();
            last = now;
            if s.paused {
                motion.current = motion.target;
            } else {
                motion.step(dt, hover || drag);
            }
            let next = if sample {
                640
            } else {
                ((s.min + motion.current * (s.max - s.min)) * GetDpiForWindow(h) as f32 / 96.)
                    .round() as i32
            };
            if (next != size || needs_resize) && !moving {
                size = next.max(1);
                needs_resize = false;
                hz = position(h, &s, size)?;
                last_capture = None;
                if log.level >= 2 {
                    log.add(format!("size={size} hz={hz} z=bottom"));
                }
            }
            let draw_size = if size > 0 { size } else { next.max(1) };
            // Capture only the circumscribed desktop patch when refraction is enabled.
            // GPU-to-GPU DXGI Desktop Duplication polls non-blocking every frame at
            // near-zero CPU cost; BitBlt fallback stays gently throttled.
            let mut refract_params = [0.0f32; 4];
            if s.refraction && !sample && !stopped && s.refraction_strength > 0. {
                let mut rect = RECT::default();
                if GetWindowRect(h, &mut rect).is_ok() {
                    let cur_rect = (rect.left, rect.top, draw_size);
                    let due = gpu.uses_gpu_duplication() || cur_rect != last_capture_rect || {
                        let interval_ms = if drag || attraction.capture > 0. || GRAB.get().is_some()
                        {
                            33
                        } else {
                            100
                        };
                        last_capture
                            .is_none_or(|t| now.duration_since(t).as_millis() >= interval_ms)
                    };
                    if due && gpu.capture_backdrop(rect.left, rect.top, draw_size as u32) {
                        last_capture = Some(now);
                        last_capture_rect = cur_rect;
                        let dupl_now = gpu.uses_gpu_duplication();
                        if last_dupl_state != Some(dupl_now) {
                            last_dupl_state = Some(dupl_now);
                            log.add(format!(
                                "refraction_backend={}",
                                if dupl_now {
                                    "dxgi_duplication"
                                } else {
                                    "bitblt"
                                }
                            ));
                        }
                    }
                    refract_params = [1.0, s.refraction_strength, 0.0, 0.0];
                }
            }
            let input = attraction.step(if s.paused { 0. } else { dt }, drag);
            let [r, g, b] = s.color;
            let args = [
                motion.time,
                motion.current,
                motion.hover,
                motion.burst,
                s.brightness,
                s.rotation,
                s.particles,
                s.bloom,
                s.lens,
                s.opacity,
                s.quality,
                s.effects,
                r,
                g,
                b,
                s.debug as u8 as f32,
            ];
            let begin = Instant::now();
            if let Err(e) = gpu.draw_with_refraction(draw_size as u32, args, input, refract_params)
            {
                log.add(format!("device_error={:?}", e.code()));
                drop(gpu);
                gpu = Renderer::new(h, "auto")?;
                last_capture = None;
                gpu.draw_with_refraction(draw_size as u32, args, input, refract_params)?;
                log.add("recovered".into());
            }
            if sample {
                gpu.snapshot(&directory().join("preview.bmp"))?;
                break;
            }
            if log.times.len() == 2048 {
                log.times.pop_front();
            }
            log.times.push_back(begin.elapsed().as_micros());
            log.frames += 1;
            if log.frames == 1 {
                log.add(format!(
                    "first_frame_ms={} size={size}",
                    start.elapsed().as_millis()
                ));
            }
        }
        let mut rate = motion.fps(
            stopped,
            hover
                || drag
                || GRAB.get().is_some()
                || attraction.strength > 0.01
                || attraction.capture > 0.,
            &s,
            hz,
        );
        // Keep live refraction and inflow fluid when active (unless paused, hidden, or eco mode).
        if rate > 0 && s.refraction && s.gpu != "eco" {
            let floor = if hover || drag || GRAB.get().is_some() {
                60
            } else {
                s.fps.min(30)
            };
            rate = rate.max(floor.min(hz));
        }
        if rate != fps {
            fps = rate;
            let _ = KillTimer(Some(h), 1);
            if fps > 0 {
                SetTimer(Some(h), 1, 1000u32.div_ceil(fps), None);
            }
            log.add(format!(
                "fps={fps} hidden={hidden} blocked={blocked} hover={hover} drag={drag} paused={}",
                s.paused
            ));
        }
    }
    log.summary();
    for hook in hooks {
        if !hook.is_invalid() {
            let _ = UnhookWinEvent(hook);
        }
    }
    if let Some(p) = power {
        let _ = UnregisterPowerSettingNotification(p);
    }
    let _ = WTSUnRegisterSessionNotification(h);
    drop(guard);
    drop(gpu);
    DestroyWindow(h)?;
    Ok(())
}
fn main() {
    unsafe {
        let result = run();
        if let Err(e) = result {
            let _ = std::fs::write(directory().join("failure.log"), format!("{e:?}"));
            if !std::env::args().any(|a| a.starts_with("--")) {
                notice(&format!("Event Horizon error: {e}"));
            }
            std::process::exit(1)
        }
        OleUninitialize();
    }
}

#[cfg(test)]
mod shell_class_tests {
    use super::is_shell_class;

    fn utf16(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn matches_expected_shell_classes_without_alloc() {
        assert!(is_shell_class(&utf16("Progman")));
        assert!(is_shell_class(&utf16("WorkerW")));
        assert!(is_shell_class(&utf16("Shell_TrayWnd")));
        assert!(!is_shell_class(&utf16("Notepad")));
        assert!(!is_shell_class(&utf16("Progman2")));
        assert!(!is_shell_class(&[]));
    }
}

#[cfg(test)]
mod drag_tests {
    use super::*;

    #[test]
    fn release_restores_widget_between_app_and_marked_desktop() -> Result<()> {
        unsafe {
            let window = || {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    w!("STATIC"),
                    None,
                    WS_POPUP | WS_VISIBLE,
                    -24000,
                    -24000,
                    64,
                    64,
                    None,
                    None,
                    None,
                    None,
                )
            };
            let desktop = window()?;
            SetPropW(
                desktop,
                w!("rustyfiles.DesktopCover"),
                Some(HANDLE(desktop.0)),
            )?;
            let app = window()?;
            let widget = window()?;
            GRAB.set(Some((2, 2, true)));
            desktop_layer(widget);
            assert_eq!(GetWindow(app, GW_HWNDPREV)?, widget);
            proc(widget, WM_LBUTTONUP, WPARAM(0), LPARAM(0));
            assert!(DROP_PENDING.get());
            assert!(GRAB.get().is_none());
            DROP_PENDING.set(false);
            desktop_layer(widget);
            assert_eq!(GetWindow(desktop, GW_HWNDPREV)?, widget);
            assert_eq!(GetWindow(widget, GW_HWNDPREV)?, app);
            assert!(covered(widget, false));
            DestroyWindow(app)?;
            assert!(!covered(widget, false));
            DestroyWindow(widget)?;
            RemovePropW(desktop, w!("rustyfiles.DesktopCover"))?;
            DestroyWindow(desktop)?;
        }
        Ok(())
    }
}
