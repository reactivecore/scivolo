//! Keeping the cache directory small: last-use marks, and removal of what went unused.

use std::fs::File;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::time::{Duration, SystemTime};

/// How long a compiled script may go unused before it is removed.
pub const UNUSED: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// How long a library image may go unused before building another removes it.
pub const IMAGE_UNUSED: Duration = Duration::from_secs(24 * 60 * 60);
/// How long a half-written entry, left by a build that did not finish, is kept.
pub const ABANDONED: Duration = Duration::from_secs(24 * 60 * 60);
/// How long after pruning a cache directory it is pruned again at the earliest.
pub const PRUNED: Duration = Duration::from_secs(60 * 60);

/// Whether `dir` was last pruned at least `PRUNED` ago, by the time of its file `pruned`; if so,
/// sets that time to now.
pub fn prune_due(dir: &Path) -> bool {
    let stamp = dir.join("pruned");
    let since = std::fs::metadata(&stamp).and_then(|m| m.modified());
    if since.is_ok_and(|t| t.elapsed().is_ok_and(|e| e < PRUNED)) {
        return false;
    }
    let _ = File::create(&stamp).and_then(|f| f.set_modified(SystemTime::now()));
    true
}

/// Whether `s` is a cache key as the cache names its entries: 16 lowercase hex digits.
pub fn is_key(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Whether `s` is `key_prefix`, a cache key, `suffix` and a process id, as the cache names what
/// a build writes before moving it into place.
pub fn is_staging(s: &str, key_prefix: &str, suffix: &str) -> bool {
    s.strip_prefix(key_prefix).and_then(|rest| rest.split_at_checked(16)).is_some_and(|(key, rest)| {
        is_key(key)
            && rest
                .strip_prefix(suffix)
                .is_some_and(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Whether `s` names a library image: `libs-`, a cache key and `.img`.
pub fn is_image(s: &str) -> bool {
    s.strip_prefix("libs-").and_then(|n| n.strip_suffix(".img")).is_some_and(is_key)
}

/// Links each library image of cache directory `from` that cache directory `to` lacks into
/// `to`, or copies it where linking fails; removes the images of `to` unused for `IMAGE_UNUSED`.
pub fn share_images(from: &Path, to: &Path) {
    let Ok(entries) = std::fs::read_dir(from) else { return };
    let _ = std::fs::create_dir_all(to);
    prune(to, IMAGE_UNUSED, is_image);
    let names = entries.flatten().map(|e| e.file_name()).filter(|n| n.to_str().is_some_and(is_image));
    for name in names {
        let (source, target) = (from.join(&name), to.join(&name));
        if std::fs::hard_link(&source, &target).is_ok() || target.exists() {
            continue;
        }
        let staging = staging_path(&target);
        let copied =
            std::fs::OpenOptions::new().write(true).create_new(true).open(&staging).and_then(|mut file| {
                std::io::copy(&mut File::open(&source)?, &mut file)?;
                file.set_modified(SystemTime::now())
            });
        if copied.and_then(|()| std::fs::rename(&staging, &target)).is_err() {
            let _ = std::fs::remove_file(&staging);
        }
    }
}

/// Names a file in the directory of `path` that only this thread writes before renaming it to
/// `path`: its name with `.tmp`, the process id and a hash of the thread's id.
pub fn staging_path(path: &Path) -> std::path::PathBuf {
    let mut thread = rustc_hash::FxHasher::default();
    std::thread::current().id().hash(&mut thread);
    path.with_extension(format!("tmp{}{:06}", std::process::id(), thread.finish() % 1_000_000))
}

/// Marks file or directory `path` as used now.
pub fn touch(path: &Path) {
    let _ = File::open(path).and_then(|f| f.set_modified(SystemTime::now()));
}

/// Removes the entries of `dir` whose names `ours` accepts and that went unused for `age`,
/// without following symbolic links.
pub fn prune(dir: &Path, age: Duration, ours: impl Fn(&str) -> bool) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let named = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(&ours));
    for path in named {
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if !meta.modified().is_ok_and(|t| t.elapsed().unwrap_or_default() >= age) {
            continue;
        }
        let _ = if meta.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
    }
}

#[cfg(test)]
mod tests {
    use super::{ABANDONED, UNUSED, is_key, is_staging, prune, prune_due, share_images, touch};
    use std::fs::{self, File};
    use std::time::{Duration, SystemTime};

    fn age(path: &std::path::Path, days: u64) {
        let then = SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
        File::open(path).and_then(|f| f.set_modified(then)).expect("an entry");
    }

    #[test]
    fn names_are_ours_only() {
        assert!(is_key("0123456789abcdef"));
        assert!(!is_key("0123456789ABCDEF") && !is_key("deploy") && !is_key("0123456789abcde"));
        assert!(is_staging("0123456789abcdef.42", "", "."));
        assert!(is_staging("libs-0123456789abcdef.tmp7", "libs-", ".tmp"));
        assert!(!is_staging("0123456789abcdef.", "", ".") && !is_staging("backup.sh", "", "."));
    }

    #[test]
    fn prunes_what_went_unused() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmp/cache-test")
            .join(std::process::id().to_string());
        let (old, used, young) = ("00000000000000aa", "00000000000000bb", "00000000000000cc");
        for entry in [old, used, young, "0000000000000dd0.1", "deploy"] {
            fs::create_dir_all(dir.join(entry)).expect("a directory");
        }
        fs::write(dir.join("notes"), b"x").expect("a file");
        for entry in [old, used, "0000000000000dd0.1", "deploy", "notes"] {
            age(&dir.join(entry), 40);
        }
        touch(&dir.join(used));
        let due = [prune_due(&dir), prune_due(&dir)];
        prune(&dir, UNUSED, is_key);
        prune(&dir, ABANDONED, |n| is_staging(n, "", "."));
        let left: Vec<bool> = [old, used, young, "0000000000000dd0.1", "deploy", "notes", "pruned"]
            .iter()
            .map(|e| dir.join(e).exists())
            .collect();
        age(&dir.join("pruned"), 1);
        let due_again = prune_due(&dir);
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(left, [false, true, true, false, true, true, true]);
        assert_eq!((due, due_again), ([true, false], true));
    }

    #[test]
    fn shares_the_images_a_cache_lacks() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmp/share-test")
            .join(std::process::id().to_string());
        let (from, to) = (dir.join("from"), dir.join("to"));
        let (new, held) = ("libs-00000000000000aa.img", "libs-00000000000000bb.img");
        fs::create_dir_all(&to).and_then(|()| fs::create_dir_all(&from)).expect("the directories");
        fs::write(to.join(held), b"to's").expect("a file");
        for (name, data) in [(new, "image"), (held, "from's"), ("snap-00000000000000aa.bin", "snapshot")] {
            fs::write(from.join(name), data).expect("a file");
        }
        share_images(&from, &to);
        let read = |name: &str| fs::read_to_string(to.join(name)).ok();
        let shared = [read(new), read(held), read("snap-00000000000000aa.bin")];
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(shared, [Some("image".into()), Some("to's".into()), None]);
    }
}
