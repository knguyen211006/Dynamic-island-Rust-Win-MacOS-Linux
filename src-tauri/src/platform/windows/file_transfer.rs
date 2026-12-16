use std::mem::size_of;
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::{
    Foundation::{GlobalFree, BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HANDLE, HGLOBAL, HWND, S_OK},
    System::{
        Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL},
        DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, SetClipboardData},
        Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
        Ole::{DoDragDrop, IDropSource, OleInitialize, OleUninitialize, CF_HDROP, DROPEFFECT, DROPEFFECT_COPY},
    },
    UI::{
        Shell::{DragQueryFileW, IShellItem, SHCreateItemFromParsingName, BHID_DataObject, DROPFILES, HDROP},
        WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE},
    },
};
use windows_core::{implement, interface, Interface, IUnknown, IUnknown_Vtbl, HRESULT};

const FILE_FORMAT: u32 = CF_HDROP.0 as u32;

struct OpenGuard;
impl Drop for OpenGuard {
    fn drop(&mut self) {
        unsafe { let _ = CloseClipboard(); }
    }
}

fn query_files(drop: HDROP) -> Option<Vec<String>> {
    unsafe {
        let count = DragQueryFileW(drop, u32::MAX, None);
        if count == 0 { return None; }
        (0..count).map(|i| {
            let len = DragQueryFileW(drop, i, None);
            if len == 0 || len > 32768 { return None; }
            let mut buf = vec![0u16; len as usize + 1];
            if DragQueryFileW(drop, i, Some(&mut buf)) != len { return None; }
            String::from_utf16(&buf[..len as usize]).ok()
        }).collect()
    }
}

pub(crate) fn read_clipboard_files() -> Option<Vec<String>> {
    unsafe {
        IsClipboardFormatAvailable(FILE_FORMAT).ok()?;
        OpenClipboard(None).ok()?;
        let _open = OpenGuard;
        // The system owns this HDROP. Its lifetime ends at CloseClipboard.
        query_files(HDROP(GetClipboardData(FILE_FORMAT).ok()?.0))
    }
}

struct DropMemory(HGLOBAL);
impl Drop for DropMemory {
    fn drop(&mut self) {
        unsafe { let _ = GlobalFree(self.0); }
    }
}

fn drop_memory(paths: &[String]) -> Option<DropMemory> {
    let mut names = Vec::new();
    for path in paths {
        if path.is_empty() || path.contains('\0') { return None; }
        names.extend(path.encode_utf16());
        names.push(0);
    }
    names.push(0);
    let header = DROPFILES {
        pFiles: size_of::<DROPFILES>() as u32,
        fWide: BOOL(1),
        ..Default::default()
    };
    unsafe {
        let bytes = size_of::<DROPFILES>() + names.len() * size_of::<u16>();
        let mem = DropMemory(GlobalAlloc(GMEM_MOVEABLE, bytes).ok()?);
        let ptr = GlobalLock(mem.0).cast::<DROPFILES>();
        if ptr.is_null() { return None; }
        ptr.write(header);
        std::ptr::copy_nonoverlapping(names.as_ptr(), ptr.add(1).cast::<u16>(), names.len());
        let _ = GlobalUnlock(mem.0);
        Some(mem)
    }
}

struct Owner(HWND);
impl Drop for Owner {
    fn drop(&mut self) {
        unsafe { let _ = DestroyWindow(self.0); }
    }
}

pub(crate) fn copy_files_to_clipboard(paths: &[String]) -> bool {
    let Some(mem) = drop_memory(paths) else { return false };
    unsafe {
        // EmptyClipboard needs a non-null owner. Use a thread-local message window.
        let Ok(hwnd) = CreateWindowExW(Default::default(), w!("STATIC"), PCWSTR::null(),
            Default::default(), 0, 0, 0, 0, HWND_MESSAGE, None, None, None) else { return false };
        let _owner = Owner(hwnd);
        for attempt in 0..5 {
            if OpenClipboard(hwnd).is_ok() {
                let _open = OpenGuard;
                if EmptyClipboard().is_err() || SetClipboardData(FILE_FORMAT, HANDLE(mem.0.0)).is_err() {
                    return false;
                }
                std::mem::forget(mem); // Ownership transferred to Windows.
                return true;
            }
            if attempt < 4 { std::thread::sleep(Duration::from_millis(10)); }
        }
    }
    false
}

// Project the two IDropSource methods locally. windows 0.58 gates its generated
// implementation on extra features. The native DWORD key mask is a u32.
#[interface("00000121-0000-0000-c000-000000000046")]
unsafe trait IFileDropSource: IUnknown {
    fn query_continue_drag(&self, escape: BOOL, keys: u32) -> HRESULT;
    fn give_feedback(&self, effect: DROPEFFECT) -> HRESULT;
}

#[implement(IFileDropSource)]
struct FileDropSource(Instant);

impl IFileDropSource_Impl for FileDropSource_Impl {
    unsafe fn query_continue_drag(&self, escape: BOOL, keys: u32) -> HRESULT {
        const MK_LBUTTON: u32 = 1;
        if escape.as_bool() || self.0.elapsed() > Duration::from_secs(30) {
            DRAGDROP_S_CANCEL
        } else if keys & MK_LBUTTON == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }
    unsafe fn give_feedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

struct OleGuard;
impl Drop for OleGuard {
    fn drop(&mut self) { unsafe { OleUninitialize() } }
}

fn shell_data(path: &str) -> windows_core::Result<IDataObject> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let data: IDataObject = item.BindToHandler(None, &BHID_DataObject)?;
        data.QueryGetData(&FORMATETC {
            cfFormat: CF_HDROP.0, dwAspect: DVASPECT_CONTENT.0, lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32, ..Default::default()
        }).ok()?;
        Ok(data)
    }
}

fn drag_on_sta(path: &str) -> windows_core::Result<bool> {
    unsafe {
        OleInitialize(None)?;
        let _ole = OleGuard;
        let data = shell_data(path)?;
        let source: IFileDropSource = FileDropSource(Instant::now()).into();
        let source: IDropSource = source.cast()?;
        if !super::is_left_mouse_down() { return Ok(false); }
        let mut effect = DROPEFFECT::default();
        let status = DoDragDrop(&data, &source, DROPEFFECT_COPY, &mut effect);
        Ok(status == DRAGDROP_S_DROP && effect.contains(DROPEFFECT_COPY))
    }
}

pub(crate) fn try_drag(path: &str) -> bool {
    if !super::is_left_mouse_down() { return false; }
    let path = path.to_owned();
    std::thread::Builder::new().name("shelf-ole".into())
        .spawn(move || drag_on_sta(&path).unwrap_or(false))
        .is_ok_and(|worker| worker.join().unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdrop_roundtrips_multiple_utf16_paths_without_touching_system_clipboard() {
        let paths = vec![r"C:\Tài liệu\ảnh 🐋.png".into(), r"C:\File 2.pdf".into()];
        let memory = drop_memory(&paths).unwrap();
        assert_eq!(query_files(HDROP(memory.0.0)).unwrap(), paths);
        assert!(drop_memory(&["bad\0path".into()]).is_none());
    }

    #[test]
    fn ole_shell_offers_hdrop_and_source_handles_release_and_cancel() {
        unsafe {
            OleInitialize(None).unwrap();
            let _ole = OleGuard;
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
            let _data = shell_data(path.to_str().unwrap()).unwrap();
            let source: IFileDropSource = FileDropSource(Instant::now()).into();
            let ole: IDropSource = source.cast().unwrap();
            assert_eq!(ole.GiveFeedback(DROPEFFECT_COPY), DRAGDROP_S_USEDEFAULTCURSORS);
            assert_eq!(source.query_continue_drag(BOOL(0), 1), S_OK);
            assert_eq!(source.query_continue_drag(BOOL(0), 0), DRAGDROP_S_DROP);
            assert_eq!(source.query_continue_drag(BOOL(1), 1), DRAGDROP_S_CANCEL);
        }
    }
}
