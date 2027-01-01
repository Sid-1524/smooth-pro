//! Host Windows' registered out-of-process preview handlers for supported local files.
use std::path::Path;
use windows::{core::{HSTRING, Interface, PCWSTR, PWSTR, w}, Win32::{Foundation::{HWND, RECT}, System::Com::{CLSIDFromString, CoCreateInstance, CLSCTX_LOCAL_SERVER}, UI::Shell::{AssocQueryStringW, ASSOCF_NONE, ASSOCSTR_SHELLEXTENSION, IPreviewHandler, PropertiesSystem::{IInitializeWithFile, IInitializeWithStream}, SHCreateStreamOnFileEx}}};

const PREVIEW_IID: PCWSTR = w!("{8895b1c6-b41f-4c1c-a562-0d564250836f}");
const READ_SHARE: u32 = 0x40; // STGM_READ | STGM_SHARE_DENY_NONE

fn handler(path: &Path) -> Option<windows::core::GUID> {
    let ext = format!(".{}", path.extension()?.to_string_lossy());
    let ext = HSTRING::from(ext);
    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    unsafe {
        AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_SHELLEXTENSION, &ext, PREVIEW_IID, Some(PWSTR(buf.as_mut_ptr())), &mut len).ok().ok()?;
        CLSIDFromString(PCWSTR(buf.as_ptr())).ok()
    }
}

pub(super) struct Preview(IPreviewHandler);
impl Drop for Preview {
    fn drop(&mut self) { unsafe { let _ = self.0.Unload(); } }
}

impl Preview {
    pub(super) fn start(parent: windows_sys::Win32::Foundation::HWND, path: &Path, r: smooth_shapes::geom::Rect) -> Option<Self> {
        let clsid = handler(path)?;
        let name = HSTRING::from(path.as_os_str());
        unsafe {
            // Out-of-process handlers avoid loading third-party preview DLLs into the file manager.
            let preview: IPreviewHandler = CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER).ok()?;
            let stream = preview.cast::<IInitializeWithStream>().ok().and_then(|init| {
                let stream = SHCreateStreamOnFileEx(&name, READ_SHARE, 0, false, None).ok()?;
                init.Initialize(&stream, READ_SHARE).ok()
            });
            let initialized = stream.is_some() || preview.cast::<IInitializeWithFile>().ok().is_some_and(|init| init.Initialize(&name, READ_SHARE).is_ok());
            if !initialized { return None; }
            let result = Self(preview);
            let bounds = bounds(r);
            result.0.SetWindow(HWND(parent), &bounds).ok()?;
            result.0.DoPreview().ok()?;
            Some(result)
        }
    }

    pub(super) fn resize(&self, r: smooth_shapes::geom::Rect) {
        unsafe { let _ = self.0.SetRect(&bounds(r)); }
    }
}

fn bounds(r: smooth_shapes::geom::Rect) -> RECT {
    RECT { left: r.x as i32, top: r.y as i32, right: r.right() as i32, bottom: r.bottom() as i32 }
}

#[cfg(test)]
#[test]
fn an_unknown_extension_has_no_registered_handler() {
    assert!(handler(Path::new("file.smooth_extension_that_does_not_exist")).is_none());
}

#[cfg(test)]
#[test]
#[ignore = "Requires a registered out-of-process text preview handler"]
fn windows_preview_handler_can_show_resize_and_unload_a_file() {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let path = std::env::temp_dir().join(format!("smooth-pane-native-{}.txt", std::process::id()));
    std::fs::write(&path, "Preview test").unwrap();
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let host = CreateWindowExW(0, class.as_ptr(), std::ptr::null(), WS_POPUP, 0, 0, 300, 300, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
        assert!(!host.is_null());
        let preview = Preview::start(host, &path, smooth_shapes::geom::rect(0.0, 0.0, 250.0, 250.0)).expect("registered handler opens the preview");
        preview.resize(smooth_shapes::geom::rect(0.0, 0.0, 200.0, 200.0));
        drop(preview);
        DestroyWindow(host);
        CoUninitialize();
    }
    std::fs::remove_file(path).unwrap();
}
