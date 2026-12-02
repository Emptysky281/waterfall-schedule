//! Loading / saving the data file, and daily backups.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use jiff::civil::Date;

use crate::model::Data;

pub const DATA_FILE: &str = "schedule_data.json";
const BACKUP_DIR: &str = "backup";
const BACKUP_PREFIX: &str = "schedule_data-";
/// How many daily backups to keep.
pub const BACKUP_KEEP: usize = 30;

/// Portable: the data file lives next to the executable.
pub fn data_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
        .join(DATA_FILE)
}

pub struct Loaded {
    pub data: Data,
    pub message: Option<String>,
    /// Saving would overwrite a file we could not read — refuse to save.
    pub save_blocked: bool,
}

pub fn load(path: &Path) -> Loaded {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Loaded {
                data: Data::default(),
                message: None,
                save_blocked: false,
            };
        }
        Err(e) => {
            return Loaded {
                data: Data::default(),
                message: Some(format!("读取数据失败（本次不会保存，以免覆盖）：{e}")),
                save_blocked: true,
            };
        }
    };
    match serde_json::from_str::<Data>(&text) {
        Ok(mut data) => {
            data.fix_next_id();
            Loaded {
                data,
                message: None,
                save_blocked: false,
            }
        }
        Err(e) => {
            // Keep the broken file around instead of silently overwriting it.
            let stamp = jiff::Timestamp::now().as_second();
            let backup = path.with_file_name(format!("schedule_data.broken-{stamp}.json"));
            match fs::rename(path, &backup) {
                Ok(()) => Loaded {
                    data: Data::default(),
                    message: Some(format!(
                        "数据文件解析失败，已备份为 {}：{e}",
                        backup.display()
                    )),
                    save_blocked: false,
                },
                Err(re) => Loaded {
                    data: Data::default(),
                    message: Some(format!("数据文件解析失败且无法备份（本次不会保存）：{e}; {re}")),
                    save_blocked: true,
                },
            }
        }
    }
}

/// Write via a temp file + rename, so a crash mid-write can't corrupt the data file.
pub fn write_atomic(path: &Path, contents: &str) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, contents)?;
    fs::rename(&tmp, path)
}

pub fn save(path: &Path, data: &Data) -> io::Result<()> {
    let json = serde_json::to_string_pretty(data).map_err(io::Error::other)?;
    write_atomic(path, &json)
}

pub fn backup_dir(data_file: &Path) -> PathBuf {
    data_file.with_file_name(BACKUP_DIR)
}

/// Before the first save of a day: copy the current data file to
/// `backup/schedule_data-YYYY-MM-DD.json` (once per day), then keep only the
/// newest [`BACKUP_KEEP`] backups. Returns the backup path if one was written.
pub fn daily_backup(data_file: &Path, day: Date) -> io::Result<Option<PathBuf>> {
    if !data_file.exists() {
        return Ok(None);
    }
    let dir = backup_dir(data_file);
    let target = dir.join(format!("{BACKUP_PREFIX}{day}.json"));
    if target.exists() {
        return Ok(None);
    }
    fs::create_dir_all(&dir)?;
    fs::copy(data_file, &target)?;
    prune_backups(&dir, BACKUP_KEEP)?;
    Ok(Some(target))
}

fn prune_backups(dir: &Path, keep: usize) -> io::Result<()> {
    let mut backups: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(BACKUP_PREFIX) && n.ends_with(".json"))
        })
        .collect();
    // ISO dates in the name sort chronologically.
    backups.sort();
    let excess = backups.len().saturating_sub(keep);
    for old in &backups[..excess] {
        fs::remove_file(old)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Loc;

    /// A fresh, empty directory under the system temp dir.
    fn temp_dir(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "waterfall_test_{name}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn date(s: &str) -> Date {
        s.parse().unwrap()
    }

    #[test]
    fn save_then_load() {
        let dir = temp_dir("save_load");
        let path = dir.join(DATA_FILE);
        let mut d = Data::default();
        d.add_card(Loc::Pool, "a".into());
        save(&path, &d).unwrap();
        let loaded = load(&path);
        assert!(loaded.message.is_none());
        assert_eq!(loaded.data, d);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn broken_file_is_kept_aside() {
        let dir = temp_dir("broken");
        let path = dir.join(DATA_FILE);
        fs::write(&path, "{ not json").unwrap();
        let loaded = load(&path);
        assert!(!loaded.save_blocked);
        assert!(loaded.message.unwrap().contains("备份"));
        assert!(!path.exists());
        let kept: Vec<_> = fs::read_dir(&dir).unwrap().collect();
        assert_eq!(kept.len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn one_backup_per_day_and_old_ones_pruned() {
        let dir = temp_dir("backup");
        let path = dir.join(DATA_FILE);
        // Nothing to back up yet.
        assert!(daily_backup(&path, date("2026-12-01")).unwrap().is_none());

        fs::write(&path, "v1").unwrap();
        let b = daily_backup(&path, date("2026-12-01")).unwrap().unwrap();
        assert_eq!(fs::read_to_string(&b).unwrap(), "v1");
        // Same day again: the morning backup is kept, not overwritten.
        fs::write(&path, "v2").unwrap();
        assert!(daily_backup(&path, date("2026-12-01")).unwrap().is_none());
        assert_eq!(fs::read_to_string(&b).unwrap(), "v1");

        // 40 more days -> only the newest BACKUP_KEEP remain.
        let start = date("2026-12-02");
        for i in 0..40 {
            let day = start.saturating_add(crate::dates::days(i));
            daily_backup(&path, day).unwrap();
        }
        let mut names: Vec<String> = fs::read_dir(backup_dir(&path))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names.len(), BACKUP_KEEP);
        assert_eq!(names.last().unwrap(), "schedule_data-2027-01-10.json");
        fs::remove_dir_all(dir).unwrap();
    }
}
