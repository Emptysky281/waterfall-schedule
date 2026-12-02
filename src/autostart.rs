//! 开机自启 (start at login) via the per-user `Run` key:
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. No admin rights needed.
//!
//! Windows also remembers if the user switched the entry off in Task Manager /
//! Settings → Apps → Startup (`...\Explorer\StartupApproved\Run`); in that case the
//! `Run` value still exists but Windows won't start it, so we report it as disabled,
//! and turning it on here clears that flag.

use std::io;
use std::path::Path;

/// Where the entry lives. A parameter so tests can use a scratch key.
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a> {
    /// Key (under HKCU) holding the command line.
    pub run_key: &'a str,
    /// Key (under HKCU) where Windows marks startup entries as disabled.
    pub approved_key: &'a str,
    pub name: &'a str,
}

/// The real entry used by the app.
pub const ENTRY: Entry<'static> = Entry {
    run_key: r"Software\Microsoft\Windows\CurrentVersion\Run",
    approved_key: r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
    name: "瀑布日程",
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Off,
    /// Starts this program at login.
    On,
    /// Our entry exists but was switched off in Task Manager / Settings.
    DisabledBySystem,
    /// The entry starts another copy of the program (e.g. the exe was moved).
    Elsewhere(String),
}

/// Command line stored in the registry for `exe`.
pub fn command_for(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

fn points_to(command: &str, exe: &Path) -> bool {
    command
        .trim()
        .trim_matches('"')
        .eq_ignore_ascii_case(&exe.display().to_string())
}

/// StartupApproved values are 12 bytes; an odd first byte (0x03, 0x07…) means "disabled".
fn approved_says_disabled(bytes: &[u8]) -> bool {
    bytes.first().is_some_and(|b| b & 1 == 1)
}

pub fn status(entry: Entry<'_>, exe: &Path) -> io::Result<Status> {
    let Some(command) = imp::read_string(entry.run_key, entry.name)? else {
        return Ok(Status::Off);
    };
    if !points_to(&command, exe) {
        return Ok(Status::Elsewhere(command));
    }
    let disabled = imp::read_bytes(entry.approved_key, entry.name)?
        .is_some_and(|b| approved_says_disabled(&b));
    Ok(if disabled { Status::DisabledBySystem } else { Status::On })
}

/// Turn starting `exe` at login on or off.
pub fn set(entry: Entry<'_>, exe: &Path, on: bool) -> io::Result<()> {
    // Either way, drop a stale "disabled in Task Manager" flag for our entry.
    imp::delete_value(entry.approved_key, entry.name)?;
    if on {
        imp::write_string(entry.run_key, entry.name, &command_for(exe))
    } else {
        imp::delete_value(entry.run_key, entry.name)
    }
}

#[cfg(windows)]
mod imp {
    use std::io;

    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};

    fn hkcu() -> RegKey {
        RegKey::predef(HKEY_CURRENT_USER)
    }

    /// `Ok(None)` if the key or the value doesn't exist.
    fn missing_ok<T>(r: io::Result<T>) -> io::Result<Option<T>> {
        match r {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn read_string(key: &str, name: &str) -> io::Result<Option<String>> {
        let Some(k) = missing_ok(hkcu().open_subkey(key))? else {
            return Ok(None);
        };
        missing_ok(k.get_value::<String, _>(name))
    }

    pub fn read_bytes(key: &str, name: &str) -> io::Result<Option<Vec<u8>>> {
        let Some(k) = missing_ok(hkcu().open_subkey(key))? else {
            return Ok(None);
        };
        Ok(missing_ok(k.get_raw_value(name))?.map(|v| v.bytes.into_owned()))
    }

    pub fn write_string(key: &str, name: &str, value: &str) -> io::Result<()> {
        let (k, _) = hkcu().create_subkey(key)?;
        k.set_value(name, &value.to_owned())
    }

    pub fn delete_value(key: &str, name: &str) -> io::Result<()> {
        let Some(k) = missing_ok(hkcu().open_subkey_with_flags(key, KEY_SET_VALUE))? else {
            return Ok(());
        };
        missing_ok(k.delete_value(name)).map(|_| ())
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io;

    fn unsupported<T>() -> io::Result<T> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "开机自启目前只支持 Windows"))
    }

    pub fn read_string(_: &str, _: &str) -> io::Result<Option<String>> {
        unsupported()
    }

    pub fn read_bytes(_: &str, _: &str) -> io::Result<Option<Vec<u8>>> {
        unsupported()
    }

    pub fn write_string(_: &str, _: &str, _: &str) -> io::Result<()> {
        unsupported()
    }

    pub fn delete_value(_: &str, _: &str) -> io::Result<()> {
        unsupported()
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::borrow::Cow;
    use std::path::PathBuf;

    use winreg::enums::{HKEY_CURRENT_USER, REG_BINARY};
    use winreg::{RegKey, RegValue};

    use super::*;

    /// A throwaway key tree under HKCU\Software, deleted when dropped.
    /// (Tests never touch the real startup entries.)
    struct Scratch {
        root: String,
        run: String,
        approved: String,
    }

    impl Scratch {
        fn new(tag: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let root = format!(r"Software\WaterfallScheduleTest_{tag}_{}_{nanos}", std::process::id());
            Self {
                run: format!(r"{root}\Run"),
                approved: format!(r"{root}\Approved"),
                root,
            }
        }

        fn entry(&self) -> Entry<'_> {
            Entry {
                run_key: &self.run,
                approved_key: &self.approved,
                name: "瀑布日程",
            }
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.root);
        }
    }

    fn exe() -> PathBuf {
        PathBuf::from(r"C:\Tools\瀑布日程\waterfall_schedule.exe")
    }

    #[test]
    fn turn_on_and_off() {
        let s = Scratch::new("onoff");
        let e = s.entry();
        assert_eq!(status(e, &exe()).unwrap(), Status::Off);
        set(e, &exe(), false).unwrap(); // turning off when already off is fine

        set(e, &exe(), true).unwrap();
        assert_eq!(status(e, &exe()).unwrap(), Status::On);
        assert_eq!(
            imp::read_string(e.run_key, e.name).unwrap().unwrap(),
            r#""C:\Tools\瀑布日程\waterfall_schedule.exe""#
        );
        // Path comparison ignores case, like Windows does.
        let upper = PathBuf::from(r"c:\TOOLS\瀑布日程\WATERFALL_SCHEDULE.EXE");
        assert_eq!(status(e, &upper).unwrap(), Status::On);

        set(e, &exe(), false).unwrap();
        assert_eq!(status(e, &exe()).unwrap(), Status::Off);
    }

    #[test]
    fn entry_for_another_copy() {
        let s = Scratch::new("elsewhere");
        let e = s.entry();
        set(e, Path::new(r"D:\old\waterfall_schedule.exe"), true).unwrap();
        assert_eq!(
            status(e, &exe()).unwrap(),
            Status::Elsewhere(r#""D:\old\waterfall_schedule.exe""#.into())
        );
        set(e, &exe(), true).unwrap();
        assert_eq!(status(e, &exe()).unwrap(), Status::On);
    }

    #[test]
    fn disabled_in_task_manager_is_detected_and_cleared() {
        let s = Scratch::new("approved");
        let e = s.entry();
        set(e, &exe(), true).unwrap();
        let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(e.approved_key).unwrap();
        let mut disabled = vec![0u8; 12];
        disabled[0] = 0x03;
        k.set_raw_value(
            e.name,
            &RegValue {
                bytes: Cow::Owned(disabled),
                vtype: REG_BINARY,
            },
        )
        .unwrap();
        assert_eq!(status(e, &exe()).unwrap(), Status::DisabledBySystem);

        set(e, &exe(), true).unwrap();
        assert_eq!(status(e, &exe()).unwrap(), Status::On);
        assert!(imp::read_bytes(e.approved_key, e.name).unwrap().is_none());
    }

    #[test]
    fn approved_flag_parsing() {
        assert!(approved_says_disabled(&[0x03, 0, 0]));
        assert!(approved_says_disabled(&[0x07]));
        assert!(!approved_says_disabled(&[0x02, 0, 0]));
        assert!(!approved_says_disabled(&[]));
    }
}
