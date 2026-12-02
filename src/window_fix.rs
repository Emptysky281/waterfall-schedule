//! Work around eframe not closing a minimized window.
//!
//! While the window is minimized eframe runs no frames, so a close request — the
//! taskbar's 「关闭窗口」, logging off, `taskkill` — is never processed and the window
//! simply stays open. We hook the window's messages: a close request arriving while
//! minimized first restores the window (without taking focus) and is then sent again
//! from the back of the message queue — i.e. after Windows has finished restoring —
//! so eframe sees a visible window and closes it the normal way, saving the data and
//! the window layout. (Passing the close on right away is too early: tested, eframe
//! still treats the window as minimized and ignores it.)

/// Install the fix on the app's main window. Must be called on the UI thread.
pub fn install_close_fix(hwnd: isize) {
    #[cfg(windows)]
    imp::install(hwnd);
    #[cfg(not(windows))]
    let _ = hwnd;
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, PostMessageW, SC_CLOSE, SW_SHOWNOACTIVATE, ShowWindow, WM_CLOSE, WM_SYSCOMMAND,
    };

    /// Any value unique among this window's subclasses.
    const SUBCLASS_ID: usize = 0x5746_4358;

    pub fn install(hwnd: isize) {
        // SAFETY: `hwnd` is our live main window, and eframe calls the app creator
        // (where this runs) on the thread that owns it, as SetWindowSubclass requires.
        unsafe { SetWindowSubclass(hwnd as HWND, Some(subclass_proc), SUBCLASS_ID, 0) };
    }

    fn is_close_request(msg: u32, wparam: WPARAM) -> bool {
        msg == WM_CLOSE || (msg == WM_SYSCOMMAND && (wparam as u32 & 0xFFF0) == SC_CLOSE)
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        // SAFETY: `hwnd` is the window this subclass is attached to; other messages
        // are passed on unchanged.
        unsafe {
            if is_close_request(msg, wparam) && IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                // Only re-send if the restore worked, so this can't loop.
                if IsIconic(hwnd) == 0 && PostMessageW(hwnd, WM_CLOSE, 0, 0) != 0 {
                    return 0;
                }
            }
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn recognizes_close_requests() {
            assert!(is_close_request(WM_CLOSE, 0));
            assert!(is_close_request(WM_SYSCOMMAND, SC_CLOSE as usize));
            // The low 4 bits of SC_* values are used by the system and must be masked.
            assert!(is_close_request(WM_SYSCOMMAND, SC_CLOSE as usize | 0x3));
            assert!(!is_close_request(WM_SYSCOMMAND, 0xF020)); // SC_MINIMIZE
            assert!(!is_close_request(0x0005, 0)); // WM_SIZE
        }
    }
}
