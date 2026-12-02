//! 防多开: only one window per data file.
//!
//! Two windows saving the same file would silently overwrite each other's changes.
//! The first launch holds a named mutex; a second launch for the same data file
//! asks the first one (via a named event) to come to the front, then exits.

use std::path::Path;

/// Stable 64-bit FNV-1a (std's hasher isn't guaranteed stable across Rust versions).
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Names of the mutex and the "show yourself" event for a data file.
/// Case-insensitive, like Windows paths; `Local\` = per login session.
fn object_names(data_path: &Path) -> (String, String) {
    let key = data_path.to_string_lossy().to_lowercase();
    let base = format!(r"Local\WaterfallSchedule-{:016x}", fnv1a(key.as_bytes()));
    (base.clone(), format!("{base}-show"))
}

pub enum Instance {
    /// We are the only one. Keep the guard alive for the whole run.
    First(Guard),
    /// Another window already has this data file open.
    AlreadyRunning,
}

/// Holds the mutex while alive.
pub struct Guard {
    #[cfg(windows)]
    _mutex: Option<imp::Handle>,
    #[cfg(windows)]
    event: Option<imp::Handle>,
}

/// Waits for "show yourself" requests from later launches.
pub struct Listener {
    #[cfg(windows)]
    event: imp::Handle,
}

pub fn start(data_path: &Path) -> Instance {
    #[cfg(windows)]
    {
        let (mutex_name, event_name) = object_names(data_path);
        match imp::create_mutex(&mutex_name) {
            Ok(Some(mutex)) => Instance::First(Guard {
                _mutex: Some(mutex),
                event: imp::create_event(&event_name).ok(),
            }),
            Ok(None) => Instance::AlreadyRunning,
            // Can't tell: run anyway rather than refuse to start.
            Err(_) => Instance::First(Guard {
                _mutex: None,
                event: None,
            }),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = data_path;
        Instance::First(Guard {})
    }
}

impl Guard {
    pub fn take_listener(&mut self) -> Option<Listener> {
        #[cfg(windows)]
        {
            self.event.take().map(|event| Listener { event })
        }
        #[cfg(not(windows))]
        {
            None
        }
    }
}

impl Listener {
    /// Call `on_request` (on a background thread) whenever another launch wants us in front.
    pub fn spawn(self, on_request: impl Fn() + Send + 'static) {
        #[cfg(windows)]
        {
            let event = self.event;
            let _ = std::thread::Builder::new()
                .name("single-instance".into())
                .spawn(move || {
                    while imp::wait(&event) {
                        on_request();
                    }
                });
        }
        #[cfg(not(windows))]
        {
            let _ = on_request;
        }
    }
}

/// Ask the running instance to come to the front. If that fails, tell the user.
pub fn activate_existing(data_path: &Path) {
    #[cfg(windows)]
    {
        let (_, event_name) = object_names(data_path);
        // The first instance creates its event right after the mutex; allow for a
        // launch that lands in between.
        for _ in 0..10 {
            if imp::signal(&event_name).is_ok() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        imp::message_box("瀑布日程", "瀑布日程已经在运行了。\n同一份数据只能开一个窗口，以免互相覆盖。");
    }
    #[cfg(not(windows))]
    {
        let _ = data_path;
    }
}

/// Restore (if minimized) and focus a native window.
pub fn bring_to_front(hwnd: isize) {
    #[cfg(windows)]
    imp::bring_to_front(hwnd);
    #[cfg(not(windows))]
    let _ = hwnd;
}

#[cfg(windows)]
mod imp {
    use std::io;
    use std::ptr;

    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
        WaitForSingleObject,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ASFW_ANY, AllowSetForegroundWindow, IsIconic, MB_ICONINFORMATION, MB_OK, MessageBoxW,
        SW_RESTORE, SetForegroundWindow, ShowWindow,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// An owned kernel handle, closed on drop.
    pub struct Handle(HANDLE);

    // Kernel handles can be used from any thread.
    unsafe impl Send for Handle {}

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: we own this valid handle.
            unsafe { CloseHandle(self.0) };
        }
    }

    fn checked(h: HANDLE) -> io::Result<Handle> {
        if h.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Handle(h))
        }
    }

    /// `Some` if we created the mutex (first instance), `None` if it already existed.
    pub fn create_mutex(name: &str) -> io::Result<Option<Handle>> {
        let name = wide(name);
        // SAFETY: valid NUL-terminated name, default security.
        let h = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
        // Read the error before anything else can change it.
        // SAFETY: plain FFI call.
        let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let handle = checked(h)?;
        Ok((!existed).then_some(handle))
    }

    /// Auto-reset, initially unset.
    pub fn create_event(name: &str) -> io::Result<Handle> {
        let name = wide(name);
        // SAFETY: valid NUL-terminated name, default security.
        checked(unsafe { CreateEventW(ptr::null(), 0, 0, name.as_ptr()) })
    }

    /// Block until the event is set. False if waiting failed.
    pub fn wait(event: &Handle) -> bool {
        // SAFETY: valid handle owned by `event`.
        unsafe { WaitForSingleObject(event.0, INFINITE) == WAIT_OBJECT_0 }
    }

    pub fn signal(event_name: &str) -> io::Result<()> {
        // We were just launched by the user, so we may hand our right to take the
        // foreground to the running instance.
        // SAFETY: plain FFI call.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        let name = wide(event_name);
        // SAFETY: valid NUL-terminated name.
        let event = checked(unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr()) })?;
        // SAFETY: valid handle.
        if unsafe { SetEvent(event.0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn bring_to_front(hwnd: isize) {
        let hwnd = hwnd as HWND;
        // SAFETY: these calls tolerate any window handle (they fail on invalid ones).
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            SetForegroundWindow(hwnd);
        }
    }

    pub fn message_box(title: &str, text: &str) {
        let (title, text) = (wide(title), wide(text));
        // SAFETY: valid NUL-terminated strings, no owner window.
        unsafe {
            MessageBoxW(ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONINFORMATION)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn unique_path(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        PathBuf::from(format!(r"C:\test\{tag}-{}-{nanos}\schedule_data.json", std::process::id()))
    }

    #[test]
    fn names_depend_on_the_data_file_not_its_case() {
        let a = object_names(Path::new(r"C:\Tools\瀑布日程\schedule_data.json"));
        let b = object_names(Path::new(r"c:\tools\瀑布日程\SCHEDULE_DATA.JSON"));
        let c = object_names(Path::new(r"D:\other\schedule_data.json"));
        assert_eq!(a, b);
        assert_ne!(a.0, c.0);
        assert!(a.0.starts_with(r"Local\WaterfallSchedule-"));
        assert_eq!(a.1, format!("{}-show", a.0));
    }

    #[cfg(windows)]
    #[test]
    fn second_start_for_the_same_file_is_refused() {
        let path = unique_path("dup");
        let first = start(&path);
        assert!(matches!(first, Instance::First(_)));
        assert!(matches!(start(&path), Instance::AlreadyRunning));
        // Another data file is independent.
        assert!(matches!(start(&unique_path("other")), Instance::First(_)));
        // Once the first one is gone, starting works again.
        drop(first);
        assert!(matches!(start(&path), Instance::First(_)));
    }

    #[cfg(windows)]
    #[test]
    fn second_launch_wakes_the_first() {
        let path = unique_path("wake");
        let Instance::First(mut guard) = start(&path) else {
            panic!("should be first");
        };
        let (tx, rx) = std::sync::mpsc::channel();
        guard.take_listener().unwrap().spawn(move || {
            let _ = tx.send(());
        });
        assert!(matches!(start(&path), Instance::AlreadyRunning));
        let (_, event_name) = object_names(&path);
        imp::signal(&event_name).unwrap();
        rx.recv_timeout(std::time::Duration::from_secs(2))
            .expect("first instance was asked to show itself");
        drop(guard);
    }
}
