//! The class files of the JDK that `java` runs (ADR 0106): its `lib/modules`, else its
//! `lib/ct.sym`.

use super::ClassInfo;
use super::jimage::Jimage;
use super::var_handle_api;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use zip::ZipArchive;

enum Source {
    Jimage(Jimage),
    /// `lib/ct.sym` and its entry of each class of one release it holds.
    CtSym {
        zip: ZipArchive<File>,
        entries: HashMap<String, String>,
    },
}

/// The classes of one JDK that several universes read.
pub type SharedJdk = Arc<Mutex<Jdk>>;

/// The JDK's classes by internal name, the JDK found on the first lookup and each class read
/// once.
#[derive(Default)]
pub struct Jdk {
    /// The classes' source and its file, none if no JDK is found.
    source: Option<Option<(Source, PathBuf)>>,
    classes: HashMap<String, Option<Arc<ClassInfo>>>,
    packages: Option<HashSet<String>>,
    /// The Java release whose API the classes are, if older than the JDK's own.
    release: Option<u16>,
}

impl Jdk {
    /// Determines the JDK's classes as of Java release `release` (dotty's `JrtClassPath` under
    /// `-java-output-version`): those of `lib/ct.sym` for that release where the JDK is newer;
    /// `Err` with the JDK's own release where it is older, or without a JDK.
    pub fn of_release(release: u16) -> Result<Jdk, String> {
        let own = home().and_then(|h| own_release(&h)).ok_or("no JDK found")?;
        if own < release {
            return Err(format!("Java release {release} on a JDK of release {own}"));
        }
        Ok(Jdk { release: (release < own).then_some(release), ..Jdk::default() })
    }

    /// Finds the JDK's class of internal name `name`, none if the JDK lacks it. Without a readable
    /// JDK, only the classes lazy values call are known, with those members.
    pub fn class(&mut self, name: &str) -> Option<&Arc<ClassInfo>> {
        if !self.classes.contains_key(name) {
            let info = match self.source() {
                Some(s) => s.bytes(name).and_then(|b| super::read(&b).ok()),
                None => var_handle_api::class(name),
            };
            self.classes.insert(name.to_owned(), info.map(Arc::new));
        }
        self.classes[name].as_ref()
    }

    /// Tells whether the JDK has class `name`, an internal name, without reading its class file.
    pub fn has_class(&mut self, name: &str) -> bool {
        if let Some(info) = self.classes.get(name) {
            return info.is_some();
        }
        match self.source() {
            Some(Source::Jimage(image)) => image.has(name),
            Some(Source::CtSym { entries, .. }) => entries.contains_key(name),
            None => var_handle_api::class(name).is_some(),
        }
    }

    /// Whether the JDK has a class in package `pkg`, an internal name such as `java/time`. Without
    /// a readable JDK, only the packages of the classes lazy values call are known.
    pub fn has_package(&mut self, pkg: &str) -> bool {
        if self.packages.is_none() {
            let names = self.source().map_or_else(var_handle_api::packages, |s| s.packages());
            let mut packages = HashSet::new();
            for name in names {
                let mut pkg = name.as_str();
                while !pkg.is_empty() && packages.insert(pkg.to_owned()) {
                    pkg = pkg.rsplit_once('/').map_or("", |(outer, _)| outer);
                }
            }
            self.packages = Some(packages);
        }
        self.packages.as_ref().is_some_and(|p| p.contains(pkg))
    }

    /// Tells whether the JDK's class files are found, not only the classes lazy values call.
    pub fn is_readable(&mut self) -> bool {
        self.source().is_some()
    }

    /// Identifies the JDK's classes: the file they come from, its `lib/modules` or `lib/ct.sym`,
    /// and the Java release whose API they are, if older than the JDK's own; none without a
    /// readable JDK.
    pub fn identity(&mut self) -> Option<(PathBuf, Option<u16>)> {
        self.source()?;
        let (_, file) = self.source.as_ref()?.as_ref()?;
        Some((file.clone(), self.release))
    }

    fn source(&mut self) -> Option<&mut Source> {
        let release = self.release;
        let open = || match release {
            Some(r) => ct_sym(&home()?, Some(release_dir_char(r)?)),
            None => open(&home()?),
        };
        self.source.get_or_insert_with(open).as_mut().map(|(source, _)| source)
    }
}

/// The feature release of the JDK at `home`, from the `JAVA_VERSION` of its `release` file.
fn own_release(home: &Path) -> Option<u16> {
    let text = std::fs::read_to_string(home.join("release")).ok()?;
    let version = text.lines().find_map(|l| l.strip_prefix("JAVA_VERSION="))?.trim_matches('"');
    version.split(['.', '-', '+']).next()?.parse().ok()
}

/// The character that stands for Java release `release` in the directory names of `lib/ct.sym`:
/// `8`, `9`, then `A` for 10 on.
fn release_dir_char(release: u16) -> Option<char> {
    char::from_digit(u32::from(release), 36).map(|c| c.to_ascii_uppercase())
}

/// The JDK's directory, the `java.home` of `JAVA_HOME`'s `java`, else of the `java` on the
/// `PATH`: the directory above the `java` binary, links resolved, if it holds the JDK's classes,
/// else the `java.home` that `java` reports (a launcher stub such as macOS's `/usr/bin/java`).
fn home() -> Option<PathBuf> {
    let java_home = std::env::var_os("JAVA_HOME").map(|h| PathBuf::from(h).join("bin"));
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs = java_home.into_iter().chain(std::env::split_paths(&path));
    let java = dirs.find_map(|d| Some(d.join("java")).filter(|j| j.is_file()))?;
    let has_classes = |h: &PathBuf| ["lib/modules", "lib/ct.sym"].iter().any(|f| h.join(f).is_file());
    let beside = java.canonicalize().ok().and_then(|j| Some(j.parent()?.parent()?.to_owned()));
    beside.filter(has_classes).or_else(|| reported_home(&java).filter(has_classes))
}

/// The `java.home` property `java` reports.
fn reported_home(java: &Path) -> Option<PathBuf> {
    let out = Command::new(java).args(["-XshowSettings:properties", "-version"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stderr);
    let line = text.lines().find_map(|l| l.trim().strip_prefix("java.home = "))?;
    Some(PathBuf::from(line))
}

fn open(home: &Path) -> Option<(Source, PathBuf)> {
    let modules = home.join("lib/modules");
    let image = Jimage::open(&modules).map(|image| (Source::Jimage(image), modules));
    image.or_else(|| ct_sym(home, None))
}

/// The classes of `lib/ct.sym` of `home` of the release `release` stands for, by default the
/// latest it holds, and that file.
fn ct_sym(home: &Path, release: Option<char>) -> Option<(Source, PathBuf)> {
    let file = home.join("lib/ct.sym");
    let zip = ZipArchive::new(File::open(&file).ok()?).ok()?;
    let names = zip.file_names().flatten().filter(|n| n.ends_with(".sig")).map(|n| n.into_owned());
    let names: Vec<String> = names.collect();
    let releases = |n: &str| n.split_once('/').map_or("", |(dir, _)| dir).to_owned();
    let wanted = match release {
        Some(r) => r,
        None => names.iter().flat_map(|n| releases(n).chars().max()).max()?,
    };
    let entries = names
        .into_iter()
        .filter(|n| releases(n).contains(wanted))
        .filter_map(|n| {
            let (_, in_module) = n.split_once('/')?.1.split_once('/')?;
            Some((in_module.strip_suffix(".sig")?.to_owned(), n.clone()))
        })
        .collect();
    Some((Source::CtSym { zip, entries }, file))
}

impl Source {
    /// The internal names of the packages of the classes.
    fn packages(&self) -> Vec<String> {
        match self {
            Source::Jimage(image) => image.packages(),
            Source::CtSym { entries, .. } => {
                entries.keys().filter_map(|n| Some(n.rsplit_once('/')?.0.to_owned())).collect()
            }
        }
    }

    /// The bytes of the class file of class `name`.
    fn bytes(&mut self, name: &str) -> Option<Vec<u8>> {
        match self {
            Source::Jimage(image) => image.bytes(name),
            Source::CtSym { zip, entries } => {
                let mut file = zip.by_name(entries.get(name)?).ok()?;
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes).ok()?;
                Some(bytes)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Jdk, Jimage, Source, ct_sym, home, own_release};

    fn reads_jdk_classes(mut jdk: Jdk) {
        let list = jdk.class("java/util/ArrayList").expect("ArrayList");
        assert_eq!(list.superclass.as_deref(), Some("java/util/AbstractList"));
        assert!(list.interfaces.iter().any(|i| i == "java/util/List"));
        assert!(list.methods.iter().any(|m| m.name == "add" && m.descriptor == "(Ljava/lang/Object;)Z"));
        let date = jdk.class("java/sql/Date").expect("java.sql.Date");
        assert_eq!(date.superclass.as_deref(), Some("java/util/Date"));
        assert!(jdk.class("scala/Predef").is_none());
        let date = jdk.class("java/time/LocalDate").expect("LocalDate");
        let dates = date.methods.iter().find(|m| m.name == "datesUntil").expect("datesUntil");
        assert_eq!(
            dates.signature.as_deref(),
            Some("(Ljava/time/LocalDate;)Ljava/util/stream/Stream<Ljava/time/LocalDate;>;")
        );
        let list = jdk.class("java/util/ArrayList").expect("ArrayList");
        assert!(list.signature.as_deref().is_some_and(|s| s.starts_with("<E:Ljava/lang/Object;>")));
        let functional = jdk.class("java/lang/FunctionalInterface").expect("FunctionalInterface");
        let runtime = [("value".to_owned(), "RUNTIME".to_owned())];
        let retention =
            functional.annotations.iter().find(|a| a.descriptor == "Ljava/lang/annotation/Retention;");
        assert_eq!(retention.map(|a| &a.enum_elements[..]), Some(&runtime[..]));
        assert!(
            jdk.has_package("java/time")
                && jdk.has_package("java")
                && !jdk.has_package("java/time/LocalDate")
        );
        assert!(
            jdk.has_class("javax/annotation/processing/Processor") && jdk.has_class("java/util/ArrayList")
        );
        assert!(!jdk.has_class("javax/annotation/Nonnull") && !jdk.has_class("javax/annotation"));
    }

    #[test]
    fn reads_jdk_classes_from_jimage_and_ct_sym() {
        let Some(home) = home() else { return eprintln!("no JDK found: skipped") };
        let modules = home.join("lib/modules");
        let mut image =
            Jimage::open(&modules).unwrap_or_else(|| panic!("an uncompressed {}", modules.display()));
        assert!(image.bytes("java/util/HexFormat").is_some(), "JDK 17's HexFormat");
        let image = Some((Source::Jimage(image), modules));
        for source in [image, ct_sym(&home, None)].into_iter().flatten() {
            reads_jdk_classes(Jdk { source: Some(Some(source)), ..Default::default() });
        }
    }

    #[test]
    fn reads_the_api_of_an_older_release() {
        let Some(own) = home().and_then(|h| own_release(&h)) else {
            return eprintln!("no JDK found: skipped");
        };
        assert!(Jdk::of_release(own + 1).is_err());
        if own < 21 {
            return eprintln!("JDK {own} older than 21: skipped");
        }
        let has_reversed = |jdk: &mut Jdk| {
            let list = jdk.class("java/util/List").expect("List");
            list.methods.iter().any(|m| m.name == "reversed")
        };
        assert!(has_reversed(&mut Jdk::of_release(21).unwrap()));
        let mut jdk17 = Jdk::of_release(17).unwrap();
        assert!(!has_reversed(&mut jdk17) && jdk17.has_class("java/util/HexFormat"));
        assert!(!jdk17.has_class("java/util/SequencedCollection"));
    }
}
