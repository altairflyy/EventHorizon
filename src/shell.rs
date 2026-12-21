use windows::{
    Win32::{
        Foundation::HWND,
        UI::{
            Shell::{SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW, ShellExecuteW},
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{Error, PCWSTR, Result, w},
};

pub fn query() -> Result<(u64, u64)> {
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: info is initialized and valid for the duration of the call; null
    // requests totals for all drives.
    unsafe {
        SHQueryRecycleBinW(PCWSTR::null(), &mut info)?;
    }
    Ok((info.i64Size.max(0) as u64, info.i64NumItems.max(0) as u64))
}

fn execute(verb: PCWSTR) -> Result<()> {
    // SAFETY: all strings are static and NUL-terminated, and no HWND is retained.
    let result = unsafe {
        ShellExecuteW(
            None,
            verb,
            w!("shell:RecycleBinFolder"),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        Err(Error::from_thread())
    } else {
        Ok(())
    }
}

pub fn open() -> Result<()> {
    execute(w!("open"))
}
pub fn properties() -> Result<()> {
    execute(w!("properties"))
}
pub fn empty() -> Result<()> {
    // Preserve the user's Windows confirmation and progress settings.
    unsafe { SHEmptyRecycleBinW(None::<HWND>, PCWSTR::null(), 0) }
}
use std::{cell::Cell, rc::Rc};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Ole::*, SystemServices::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{HRESULT, Ref, implement},
};
#[implement(IFileOperationProgressSink)]
struct Sink(Rc<Cell<bool>>);
#[allow(non_snake_case, unused_variables)]
impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn StartOperations(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, hrresult: windows_core::HRESULT) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreRenameItem(
        &self,
        dwflags: u32,
        psiitem: windows_core::Ref<IShellItem>,
        psznewname: &windows_core::PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        dwflags: u32,
        psiitem: windows_core::Ref<IShellItem>,
        psznewname: &windows_core::PCWSTR,
        hrrename: windows_core::HRESULT,
        psinewlycreated: windows_core::Ref<IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreMoveItem(
        &self,
        dwflags: u32,
        psiitem: windows_core::Ref<IShellItem>,
        psidestinationfolder: windows_core::Ref<IShellItem>,
        psznewname: &windows_core::PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        dwflags: u32,
        psiitem: windows_core::Ref<IShellItem>,
        psidestinationfolder: windows_core::Ref<IShellItem>,
        psznewname: &windows_core::PCWSTR,
        hrmove: windows_core::HRESULT,
        psinewlycreated: windows_core::Ref<IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreCopyItem(
        &self,
        dwflags: u32,
        psiitem: windows_core::Ref<IShellItem>,
        psidestinationfolder: windows_core::Ref<IShellItem>,
        psznewname: &windows_core::PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        dwflags: u32,
        psiitem: windows_core::Ref<IShellItem>,
        psidestinationfolder: windows_core::Ref<IShellItem>,
        psznewname: &windows_core::PCWSTR,
        hrcopy: windows_core::HRESULT,
        psinewlycreated: windows_core::Ref<IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreNewItem(
        &self,
        dwflags: u32,
        psidestinationfolder: windows_core::Ref<IShellItem>,
        psznewname: &windows_core::PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        dwflags: u32,
        psidestinationfolder: windows_core::Ref<IShellItem>,
        psznewname: &windows_core::PCWSTR,
        psztemplatename: &windows_core::PCWSTR,
        dwfileattributes: u32,
        hrnew: windows_core::HRESULT,
        psinewitem: windows_core::Ref<IShellItem>,
    ) -> windows_core::Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, iworktotal: u32, iworksofar: u32) -> windows_core::Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            return Err(E_ABORT.into());
        }
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        hr: HRESULT,
        new: Ref<IShellItem>,
    ) -> Result<()> {
        #[cfg(test)]
        println!("post {hr:?} new={}", new.as_ref().is_some());
        self.0.set(hr.is_ok() && new.as_ref().is_some());
        Ok(())
    }
}
fn is_safe_fixed_drive_path(wide: &[u16]) -> bool {
    if wide.len() < 4 || wide[1] != b':' as u16 || wide[2] != b'\\' as u16 {
        return false;
    }
    let drive = wide[0];
    if !((b'A' as u16..=b'Z' as u16).contains(&drive)
        || (b'a' as u16..=b'z' as u16).contains(&drive))
    {
        return false;
    }
    // Reject embedded NULs or control characters.
    !wide.iter().any(|&c| c < 0x20)
}

// Only local filesystem objects on fixed drives. Reject roots and links.
// Shell owns confirmation policy. Never retry a failed operation as a delete.
fn recycle(item: &IShellItem, hwnd: HWND) -> Result<bool> {
    use windows::Win32::Storage::FileSystem::*;
    unsafe {
        let path = item.GetDisplayName(SIGDN_FILESYSPATH)?;
        let s = path.as_wide().to_vec();
        CoTaskMemFree(Some(path.0.cast()));
        if !is_safe_fixed_drive_path(&s)
            || GetDriveTypeW(PCWSTR([s[0], b':' as u16, b'\\' as u16, 0].as_ptr())) != 3
        /* DRIVE_FIXED */
        {
            return Err(E_ACCESSDENIED.into());
        }
        let mut path = s;
        path.push(0);
        for i in 3..path.len() {
            if path[i] == b'\\' as u16 || path[i] == 0 {
                let ch = path[i];
                path[i] = 0;
                let a = GetFileAttributesW(PCWSTR(path.as_ptr()));
                path[i] = ch;
                if a == INVALID_FILE_ATTRIBUTES {
                    return Err(Error::from_thread());
                }
                if a & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                    return Err(E_ACCESSDENIED.into());
                }
            }
        }
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
        op.SetOwnerWindow(hwnd)?;
        op.SetOperationFlags(
            FOFX_RECYCLEONDELETE
                | FOFX_ADDUNDORECORD
                | FOF_WANTNUKEWARNING
                | FOF_NOERRORUI
                | FOFX_EARLYFAILURE,
        )?;
        let ok = Rc::new(Cell::new(false));
        let sink: IFileOperationProgressSink = Sink(ok.clone()).into();
        op.DeleteItem(item, &sink)?;
        op.PerformOperations()?;
        Ok(ok.get() && !op.GetAnyOperationsAborted()?.as_bool())
    }
}
#[implement(IDropTarget)]
struct Target(HWND, Cell<bool>);
impl Target {
    fn signal(&self, id: u32, a: usize, b: isize) {
        unsafe {
            let _ = PostMessageW(Some(self.0), WM_APP + id, WPARAM(a), LPARAM(b));
        }
    }
    fn check(&self, k: MODIFIERKEYS_FLAGS, e: *mut DROPEFFECT) -> Result<bool> {
        // OLE supplies a writable effect for the duration of each callback.
        let e = unsafe { e.as_mut() }.ok_or(E_POINTER)?;
        let accept =
            self.1.get() && e.0 & DROPEFFECT_MOVE.0 != 0 && k.0 & (MK_SHIFT.0 | MK_CONTROL.0) == 0;
        *e = if accept {
            DROPEFFECT_MOVE
        } else {
            DROPEFFECT_NONE
        };
        Ok(accept)
    }
}
#[allow(non_snake_case)]
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        d: Ref<IDataObject>,
        k: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        e: *mut DROPEFFECT,
    ) -> Result<()> {
        let offered = unsafe { e.as_ref() }.ok_or(E_POINTER)?.0;
        self.signal(12, 1, offered as isize);
        let supported =
            unsafe { SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(d.ok()?) };
        self.1.set(supported.is_ok());
        if let Err(err) = supported {
            self.signal(12, 2, err.code().0 as isize);
        }
        self.DragOver(k, pt, e)?;
        Ok(())
    }
    fn DragOver(&self, k: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        let ok = self.check(k, e)?;
        let packed = ((pt.x as u32 as u64) | ((pt.y as u32 as u64) << 32)) as isize;
        self.signal(2, ok as usize, packed);
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.1.set(false);
        self.signal(2, 0, 0);
        Ok(())
    }
    fn Drop(
        &self,
        d: Ref<IDataObject>,
        k: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        e: *mut DROPEFFECT,
    ) -> Result<()> {
        let accept = self.check(k, e)?;
        self.DragLeave()?;
        // Target performed the move. Never ask the source to delete originals.
        unsafe {
            *e = DROPEFFECT_NONE;
        }
        if !accept {
            self.signal(12, 3, k.0 as isize);
            return Ok(());
        }
        unsafe {
            let list: IShellItemArray = SHCreateShellItemArrayFromDataObject(d.ok()?)?;
            let n = list.GetCount()?;
            let mut done = 0;
            for i in 0..n {
                if !list
                    .GetItemAt(i)
                    .and_then(|item| recycle(&item, self.0))
                    .unwrap_or(false)
                {
                    break;
                }
                done += 1;
            }
            self.signal(3, done as usize, (n - done) as isize);
        }
        Ok(())
    }
}
pub struct Guard(HWND, u32);
impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            let _ = RevokeDragDrop(self.0);
            if self.1 != 0 {
                let _ = SHChangeNotifyDeregister(self.1);
            }
        }
    }
}
pub fn register(h: HWND) -> Result<Guard> {
    // STA, live window. The shell copies the PIDL during registration.
    unsafe {
        let target: IDropTarget = Target(h, Cell::new(false)).into();
        RegisterDragDrop(h, &target)?;
        let mut guard = Guard(h, 0);
        guard.refresh_notifications()?;
        Ok(guard)
    }
}
impl Guard {
    /// OLE belongs to the window. Only the shell subscription needs renewal.
    pub fn refresh_notifications(&mut self) -> Result<()> {
        unsafe {
            let pidl = SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, 0, None)?;
            let next = SHChangeNotifyRegister(
                self.0,
                SHCNRF_ShellLevel | SHCNRF_InterruptLevel,
                SHCNE_ALLEVENTS.0 as i32,
                WM_APP + 1,
                1,
                &SHChangeNotifyEntry {
                    pidl,
                    fRecursive: true.into(),
                },
            );
            CoTaskMemFree(Some(pidl.cast()));
            if next == 0 {
                return Err(Error::from_thread());
            }
            if self.1 != 0 && self.1 != next {
                let _ = SHChangeNotifyDeregister(self.1);
            }
            self.1 = next;
            Ok(())
        }
    }
}
#[cfg(test)]
mod path_tests {
    use super::is_safe_fixed_drive_path;

    fn utf16(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn validates_fixed_drive_paths() {
        assert!(is_safe_fixed_drive_path(&utf16(r"C:\temp\file.txt")));
        assert!(is_safe_fixed_drive_path(&utf16(r"d:\a")));
        assert!(!is_safe_fixed_drive_path(&utf16(r"C:\")));
        assert!(!is_safe_fixed_drive_path(&utf16(r"\\?\C:\temp\file.txt")));
        assert!(!is_safe_fixed_drive_path(&utf16(r"\\server\share\file")));
        assert!(!is_safe_fixed_drive_path(&utf16(r"1:\temp\file.txt")));
        assert!(!is_safe_fixed_drive_path(&utf16("C:\\temp\\bad\0name")));
    }
}

#[cfg(test)]
#[test]
#[ignore = "moves one generated temporary file to the native bin"]
fn temporary_recycle() {
    unsafe {
        OleInitialize(None).unwrap();
    }
    let p = std::env::temp_dir().join(format!("EventHorizon-α-{}.tmp", std::process::id()));
    std::fs::File::create_new(&p).unwrap();
    let item: IShellItem = unsafe {
        SHCreateItemFromParsingName(&windows::core::HSTRING::from(p.as_os_str()), None).unwrap()
    };
    let before = query().unwrap();
    let result = recycle(&item, HWND::default());
    println!(
        "confirmed={result:?}, exists={}, stats={before:?}->{:?}",
        p.exists(),
        query()
    );
    assert!(result.unwrap() && !p.exists());
    drop(item);
    unsafe { OleUninitialize() }
}

#[cfg(test)]
#[test]
#[ignore = "uses an actual temporary file and an OLE data object"]
fn ole_roundtrip() {
    unsafe {
        OleInitialize(None).unwrap();
        let p = std::env::temp_dir().join(format!("EventHorizon-ole-{}.tmp", std::process::id()));
        let f = std::fs::File::create_new(&p).unwrap();
        f.set_len(8192).unwrap();
        drop(f);
        // Match a file manager's folder-relative drag object, including non-ASCII paths.
        let mut folder = std::ptr::null_mut();
        let mut file = std::ptr::null_mut();
        SHParseDisplayName(
            &windows::core::HSTRING::from(p.parent().unwrap().as_os_str()),
            None,
            &mut folder,
            0,
            None,
        )
        .unwrap();
        SHParseDisplayName(
            &windows::core::HSTRING::from(p.as_os_str()),
            None,
            &mut file,
            0,
            None,
        )
        .unwrap();
        let data: IDataObject =
            SHCreateDataObject(Some(folder), Some(&[ILFindLastID(file)]), None).unwrap();
        CoTaskMemFree(Some(folder.cast()));
        CoTaskMemFree(Some(file.cast()));
        println!("fixture={}", p.file_name().unwrap().to_string_lossy());
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("test"),
            WS_POPUP,
            0,
            0,
            10,
            10,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let mut guard = register(h).unwrap();
        guard.refresh_notifications().unwrap();
        let target: IDropTarget = Target(h, Cell::new(false)).into();
        let mut effect = DROPEFFECT_COPY | DROPEFFECT_LINK;
        target
            .DragEnter(&data, MK_LBUTTON, POINTL::default(), &mut effect)
            .unwrap();
        assert_eq!(effect, DROPEFFECT_NONE);
        target.DragLeave().unwrap();
        effect = DROPEFFECT_MOVE | DROPEFFECT_COPY | DROPEFFECT_LINK;
        target
            .DragEnter(&data, MK_LBUTTON, POINTL::default(), &mut effect)
            .unwrap();
        assert_eq!(effect, DROPEFFECT_MOVE);
        target
            .DragOver(MK_SHIFT, POINTL::default(), &mut effect)
            .unwrap();
        assert_eq!(effect, DROPEFFECT_NONE);
        assert!(p.exists());
        effect = DROPEFFECT_MOVE;
        target
            .Drop(&data, MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut effect)
            .unwrap();
        assert_eq!(effect, DROPEFFECT_NONE);
        assert!(!p.exists());
        let mut msg = MSG::default();
        assert!(PeekMessageW(&mut msg, Some(h), WM_APP + 3, WM_APP + 3, PM_REMOVE).as_bool());
        assert_eq!(msg.wParam.0, 1);
        drop(guard);
        drop(target);
        drop(data);
        DestroyWindow(h).unwrap();
        OleUninitialize();
    }
}
