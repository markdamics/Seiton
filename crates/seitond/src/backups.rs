//! Keeps a copy of the database for each day, against mistakes: syncing copies
//! deletions too, so another device is no help with those.

use std::{
    error::Error,
    fs::{self, DirBuilder, File},
    io,
    os::unix::fs::DirBuilderExt,
    path::Path,
    sync::Mutex,
    thread,
    time::Duration,
};

use jiff::{ZonedDateTime, civil::Date};
use seiton_core::Store;

use crate::server::lock;

/// How many backups stay. Counted rather than by age, so that neither a long
/// holiday nor a wrong clock removes them all.
const KEEP: usize = 30;
/// Short, because this stands still while the computer sleeps.
const CHECK_EVERY: Duration = Duration::from_secs(10 * 60);

/// Makes the backup of each day. Never returns.
pub fn run(store: &Mutex<Store>, folder: &Path) {
    loop {
        if let Err(error) = back_up(store, folder, ZonedDateTime::now().date()) {
            eprintln!("seitond: could not make a backup, will try again: {error}");
        }
        thread::sleep(CHECK_EVERY);
    }
}

/// Does nothing if there is a backup of `day` already.
fn back_up(store: &Mutex<Store>, folder: &Path, day: Date) -> Result<(), Box<dyn Error>> {
    let path = folder.join(format!("seiton-{day}.db"));
    if path.exists() {
        return Ok(());
    }
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    // Under another name until it is complete.
    let unfinished = folder.join("unfinished.db");
    crate::remove_if_present(&unfinished)?;
    lock(store).back_up(&unfinished)?;
    File::open(&unfinished)?.sync_all()?;
    fs::rename(&unfinished, &path)?;
    remove_old(folder)?;
    Ok(())
}

fn remove_old(folder: &Path) -> io::Result<()> {
    let mut backups = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        // Leaves alone what the user may have put here.
        let day = entry.file_name().to_str().and_then(day_of);
        if let Some(day) = day {
            backups.push((day, entry.path()));
        }
    }
    backups.sort();
    let extra = backups.len().saturating_sub(KEEP);
    for (_, path) in &backups[..extra] {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn day_of(name: &str) -> Option<Date> {
    let day = name.strip_prefix("seiton-")?.strip_suffix(".db")?;
    day.parse().ok()
}

#[cfg(test)]
mod tests {
    use jiff::{Timestamp, ToSpan, civil::date};
    use seiton_core::TaskList;

    use super::*;

    #[test]
    fn one_a_day_and_only_the_latest_stay() {
        let store = Mutex::new(Store::open_in_memory(Timestamp::now).unwrap());
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().join("backups");
        let first = date(2026, 12, 28);
        back_up(&store, &folder, first).unwrap();
        fs::write(folder.join("notes.txt"), "").unwrap();

        // The first one of the day stays as it is.
        lock(&store).save_list(&TaskList::new("Home")).unwrap();
        back_up(&store, &folder, first).unwrap();
        let open = |day: Date| {
            let path = folder.join(format!("seiton-{day}.db"));
            Store::open(path, Timestamp::now).unwrap()
        };
        assert!(open(first).lists().unwrap().is_empty());

        for days in 1..=KEEP as i64 {
            back_up(&store, &folder, first + days.days()).unwrap();
        }
        assert!(!folder.join("seiton-2026-12-28.db").exists());
        assert_eq!(open(first + 1.day()).lists().unwrap().len(), 1);
        let names = fs::read_dir(&folder).unwrap();
        let names = names.map(|e| e.unwrap().file_name().into_string().unwrap());
        assert_eq!(names.filter(|name| day_of(name).is_some()).count(), KEEP);
        assert!(folder.join("notes.txt").exists());
        assert!(!folder.join("unfinished.db").exists());
    }
}
