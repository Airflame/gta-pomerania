//! Files and folders dropped on the window, with where they landed. On Windows this hooks the
//! window's messages itself: macroquad reads each dropped file into memory whole (a whole album
//! at a time) and fails on a folder, the very thing dropped most. Elsewhere it takes macroquad's
//! dropped files.

use macroquad::prelude::*;
use std::path::PathBuf;

/// Paths dropped together, and where (window coordinates).
pub struct Dropped {
    pub paths: Vec<PathBuf>,
    pub position: Vec2,
}

#[cfg(windows)]
pub use windows::{install, take};

#[cfg(not(windows))]
pub fn install() -> bool {
    true
}

#[cfg(not(windows))]
pub fn take() -> Vec<Dropped> {
    let paths: Vec<PathBuf> = get_dropped_files().into_iter().filter_map(|file| file.path).collect();
    if paths.is_empty() { Vec::new() } else { vec![Dropped { paths, position: mouse_position().into() }] }
}

#[cfg(windows)]
mod windows {
    use super::Dropped;
    use macroquad::prelude::vec2;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::Mutex;
    use winapi::shared::minwindef::{BOOL, LPARAM, LRESULT, TRUE, UINT, WPARAM};
    use winapi::shared::windef::{HWND, POINT};
    use winapi::um::processthreadsapi::GetCurrentThreadId;
    use winapi::um::shellapi::{DragAcceptFiles, DragFinish, DragQueryFileW, DragQueryPoint, HDROP};
    use winapi::um::winuser::{CallWindowProcW, EnumThreadWindows, GetClassNameW, SetWindowLongPtrW, GWLP_WNDPROC, WM_DROPFILES, WNDPROC};

    /// The class of miniquad's window.
    const WINDOW_CLASS: &str = "MINIQUADAPP";
    /// Room for a window class's name, in UTF-16 units.
    const CLASS_NAME_ROOM: usize = 64;
    /// `DragQueryFileW` gives the number of files for this index.
    const FILE_COUNT: UINT = UINT::MAX;

    /// What was dropped since it was last taken.
    static DROPPED: Mutex<Vec<Dropped>> = Mutex::new(Vec::new());
    /// miniquad's own handler of the window's messages, which gets all the others.
    static MINIQUAD_HANDLER: AtomicIsize = AtomicIsize::new(0);

    /// Takes over dropped files from miniquad's window, once it is there. Returns whether it
    /// did.
    pub fn install() -> bool {
        let mut window: HWND = std::ptr::null_mut();
        // SAFETY: the callback gets a pointer to `window`, which outlives the call
        unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(find_window), &mut window as *mut HWND as LPARAM) };
        if window.is_null() {
            return false;
        }
        // SAFETY: `window` is miniquad's window, made on this thread; `handle` keeps to the
        // signature of a window procedure and passes on what it does not handle
        unsafe {
            DragAcceptFiles(window, TRUE);
            let previous = SetWindowLongPtrW(window, GWLP_WNDPROC, handle as *const () as isize);
            MINIQUAD_HANDLER.store(previous, Ordering::SeqCst);
        }
        true
    }

    pub fn take() -> Vec<Dropped> {
        std::mem::take(&mut *DROPPED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
    }

    /// Picks miniquad's window out of the thread's windows (into the HWND `found` points to).
    unsafe extern "system" fn find_window(window: HWND, found: LPARAM) -> BOOL {
        let mut class = [0u16; CLASS_NAME_ROOM];
        // SAFETY: `class` has room for the length given; `found` is the pointer `install` passed
        let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) };
        if String::from_utf16_lossy(&class[..length.max(0) as usize]) == WINDOW_CLASS {
            unsafe { *(found as *mut HWND) = window };
            return 0;
        }
        TRUE
    }

    unsafe extern "system" fn handle(window: HWND, message: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if message == WM_DROPFILES {
            let drop = wparam as HDROP;
            // SAFETY: `drop` comes with the message and is let go of here, after the last use
            unsafe {
                let count = DragQueryFileW(drop, FILE_COUNT, std::ptr::null_mut(), 0);
                let mut paths = Vec::new();
                for index in 0..count {
                    let length = DragQueryFileW(drop, index, std::ptr::null_mut(), 0) as usize;
                    let mut name = vec![0u16; length + 1];
                    DragQueryFileW(drop, index, name.as_mut_ptr(), name.len() as UINT);
                    paths.push(PathBuf::from(OsString::from_wide(&name[..length])));
                }
                let mut point = POINT { x: 0, y: 0 };
                DragQueryPoint(drop, &mut point);
                DragFinish(drop);
                let dropped = Dropped { paths, position: vec2(point.x as f32, point.y as f32) };
                DROPPED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(dropped);
            }
            return 0;
        }
        // SAFETY: the value stored is the window procedure miniquad set, which takes the rest
        unsafe {
            let previous: WNDPROC = std::mem::transmute::<isize, WNDPROC>(MINIQUAD_HANDLER.load(Ordering::SeqCst));
            CallWindowProcW(previous, window, message, wparam, lparam)
        }
    }
}
