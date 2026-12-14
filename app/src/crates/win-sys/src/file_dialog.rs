//! Windows' Save As and Open dialogs (IFileSaveDialog, IFileOpenDialog).

use std::path::PathBuf;

use windows::Win32::Foundation::{E_FAIL, ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FileOpenDialog, FileSaveDialog,
    IFileDialog, IFileOpenDialog, IFileSaveDialog, SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, Interface as _, PCWSTR};

/// Asks where to save a file: the Save As dialog, owned by the window
/// `owner` (an HWND; 0: none), suggesting the file name `name`. `extension`
/// (without the dot) is added to a name typed without one. None: the dialog
/// was cancelled. Blocks until it closes, and joins this thread to a
/// single-threaded apartment for that time: call it on a thread of its own.
pub fn save_file(owner: isize, name: &str, extension: &str) -> windows::core::Result<Option<PathBuf>> {
    // SAFETY: plain call; balanced below when it succeeded
    let joined = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let result = show(owner, name, extension);
    if joined {
        // SAFETY: this thread's own CoInitializeEx above
        unsafe { CoUninitialize() };
    }
    result
}

fn show(owner: isize, name: &str, extension: &str) -> windows::core::Result<Option<PathBuf>> {
    // SAFETY: COM calls on an interface created here, with strings that
    // outlive each call
    unsafe {
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
        let options = dialog.GetOptions()?;
        dialog.SetOptions(options | FOS_OVERWRITEPROMPT | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST)?;
        dialog.SetFileName(&HSTRING::from(name))?;
        dialog.SetDefaultExtension(&HSTRING::from(extension))?;
        run(&dialog.cast()?, owner)
    }
}

/// Asks which file to open: the Open dialog, owned by the window `owner`
/// (0: none), listing files of `extension` (without the dot) only. None:
/// the dialog was cancelled. Blocks as [`save_file`] does: call it on a
/// thread of its own.
pub fn open_file(owner: isize, extension: &str) -> windows::core::Result<Option<PathBuf>> {
    // SAFETY: plain call; balanced below when it succeeded
    let joined = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let result = show_open(owner, extension);
    if joined {
        // SAFETY: this thread's own CoInitializeEx above
        unsafe { CoUninitialize() };
    }
    result
}

fn show_open(owner: isize, extension: &str) -> windows::core::Result<Option<PathBuf>> {
    let label = HSTRING::from(extension.to_ascii_uppercase());
    let pattern = HSTRING::from(format!("*.{extension}"));
    // SAFETY: COM calls on an interface created here, with strings that
    // outlive each call
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let options = dialog.GetOptions()?;
        dialog.SetOptions(options | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST)?;
        let filter = [COMDLG_FILTERSPEC { pszName: PCWSTR(label.as_ptr()), pszSpec: PCWSTR(pattern.as_ptr()) }];
        dialog.SetFileTypes(&filter)?;
        run(&dialog.cast()?, owner)
    }
}

/// Shows a dialog set up by the caller -> the path chosen, None when
/// cancelled
///
/// # Safety
/// COM is initialized on this thread
unsafe fn run(dialog: &IFileDialog, owner: isize) -> windows::core::Result<Option<PathBuf>> {
    // SAFETY: COM calls on the caller's interface
    unsafe {
        let parent = (owner != 0).then_some(HWND(owner as *mut _));
        if let Err(e) = dialog.Show(parent) {
            return if e.code() == ERROR_CANCELLED.to_hresult() { Ok(None) } else { Err(e) };
        }
        let item = dialog.GetResult()?;
        let path = item.GetDisplayName(SIGDN_FILESYSPATH)?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0 as *const _));
        Ok(Some(PathBuf::from(text.map_err(|_| windows::core::Error::from(E_FAIL))?)))
    }
}
