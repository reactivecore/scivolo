//! The TASTy files of a list of jars or of a library image: their package table, and each
//! file's bytes on request.

use crate::symbols::{PACKAGE_TABLE, package_table};
use libimage::Image;
use rustc_hash::FxHashMap;
use std::borrow::Cow;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use zip::ZipArchive;

/// A file's bytes, and its symbol table if an image keeps one.
pub type Contents = (Cow<'static, [u8]>, Option<&'static [u8]>);

pub enum Library {
    Jars {
        jars: Vec<Archive>,
        /// Each `.tasty` path, e.g. `scala/Option.tasty`, and the first jar that has it.
        files: FxHashMap<String, usize>,
    },
    /// Mapped for the rest of the process; its files are borrowed.
    Image(&'static Image),
}

/// A jar, read into memory, or a directory of class files; a universe shares it with its forks.
pub enum Archive {
    Zip(Mutex<ZipArchive<BufReader<File>>>),
    Dir(PathBuf),
}

impl Library {
    /// The TASTy files of `jars`, each a jar or a directory.
    pub fn open(jars: &[PathBuf]) -> io::Result<Self> {
        let mut archives = Vec::new();
        let mut files = FxHashMap::default();
        for (i, jar) in jars.iter().enumerate() {
            let archive = if jar.is_dir() {
                let mut names = Vec::new();
                files_ending(jar, "", ".tasty", &mut names)?;
                names.into_iter().for_each(|n| _ = files.entry(n).or_insert(i));
                Archive::Dir(jar.clone())
            } else {
                let zip = ZipArchive::new(BufReader::new(File::open(jar)?)).map_err(io::Error::other)?;
                for name in zip.file_names() {
                    let name = name.map_err(io::Error::other)?;
                    if name.ends_with(".tasty") {
                        files.entry(name.into_owned()).or_insert(i);
                    }
                }
                Archive::Zip(Mutex::new(zip))
            };
            archives.push(archive);
        }
        Ok(Self::Jars { jars: archives, files })
    }

    /// The package table of the TASTy files (`package_table`): the image's, else built.
    pub fn package_table(&self) -> Cow<'static, str> {
        let names: Vec<&str> = match self {
            Library::Jars { files, .. } => files.keys().map(String::as_str).collect(),
            Library::Image(image) => match image.find(PACKAGE_TABLE).map(|(t, _)| std::str::from_utf8(t)) {
                Some(Ok(table)) => return Cow::Borrowed(table),
                _ => image.names().collect(),
            },
        };
        Cow::Owned(package_table(&names))
    }

    /// The index of the jar `path` is read from, `None` in an image.
    pub fn jar_of(&self, path: &str) -> Option<usize> {
        match self {
            Library::Jars { files, .. } => files.get(path).copied(),
            Library::Image(_) => None,
        }
    }

    /// The bytes of `path`, e.g. `scala/Option.tasty`, and the symbol table an image keeps of it.
    pub fn read(&self, path: &str) -> io::Result<Contents> {
        match self {
            Library::Jars { jars, files } => {
                let Some(&jar) = files.get(path) else { return Err(io::ErrorKind::NotFound.into()) };
                Ok((Cow::Owned(jars[jar].bytes(path)?), None))
            }
            Library::Image(image) => match image.find(path) {
                Some((data, table)) => Ok((Cow::Borrowed(data), table)),
                None => Err(io::ErrorKind::NotFound.into()),
            },
        }
    }

    /// Determines whether a jar of indices `read` has a TASTy file under directory `dir`, e.g.
    /// `scala/scalanative/`.
    pub fn has_tasty_under(&self, dir: &str, read: &[usize]) -> bool {
        let Library::Jars { files, .. } = self else { return false };
        files.iter().any(|(path, jar)| path.starts_with(dir) && read.contains(jar))
    }

    /// Lists the Java class files of the jars of indices `read`, those of a package of no `.tasty`
    /// file of their top-level class's name: each internal name, e.g.
    /// `scala/runtime/BoxesRunTime`, with the first jar that has it; none in an image.
    pub fn java_classes(&self, read: &[usize]) -> io::Result<FxHashMap<String, usize>> {
        let Library::Jars { jars, files } = self else { return Ok(FxHashMap::default()) };
        let mut classes = FxHashMap::default();
        for (i, jar) in jars.iter().enumerate().filter(|(i, _)| read.contains(i)) {
            let names = match jar {
                Archive::Zip(zip) => locked(zip)
                    .file_names()
                    .map(|n| n.map(|n| n.into_owned()))
                    .collect::<Result<_, _>>()
                    .map_err(io::Error::other)?,
                Archive::Dir(dir) => {
                    let mut names = Vec::new();
                    files_ending(dir, "", ".class", &mut names)?;
                    names
                }
            };
            for name in names {
                let Some(class) = name.strip_suffix(".class") else { continue };
                let (dir, simple) = class.rsplit_once('/').unwrap_or(("", class));
                let top = simple.split('$').next().unwrap_or(simple);
                let tasty =
                    if dir.is_empty() { format!("{top}.tasty") } else { format!("{dir}/{top}.tasty") };
                let info = simple == "module-info" || simple == "package-info";
                if !info && !name.starts_with("META-INF/") && !files.contains_key(&tasty) {
                    classes.entry(class.to_owned()).or_insert(i);
                }
            }
        }
        Ok(classes)
    }

    /// Lists the `.tasty` paths read from jar `jar`, sorted; none in an image.
    pub fn tasty_paths(&self, jar: usize) -> Vec<String> {
        let Library::Jars { files, .. } = self else { return Vec::new() };
        let mut paths: Vec<String> =
            files.iter().filter(|&(_, &j)| j == jar).map(|(p, _)| p.clone()).collect();
        paths.sort();
        paths
    }

    /// Tells whether jar `jar` has the class file of internal name `class`, without reading it.
    pub fn has_class(&self, jar: usize, class: &str) -> bool {
        let Library::Jars { jars, .. } = self else { return false };
        let path = format!("{class}.class");
        match &jars[jar] {
            Archive::Zip(zip) => locked(zip).index_for_name(&path).is_some(),
            Archive::Dir(dir) => dir.join(path).is_file(),
        }
    }

    /// Reads the class file of internal name `class` from jar `jar`.
    pub fn read_class(&self, jar: usize, class: &str) -> io::Result<Vec<u8>> {
        let Library::Jars { jars, .. } = self else { return Err(io::ErrorKind::NotFound.into()) };
        jars[jar].bytes(&format!("{class}.class"))
    }
}

impl Archive {
    fn bytes(&self, path: &str) -> io::Result<Vec<u8>> {
        match self {
            Archive::Zip(zip) => {
                let mut zip = locked(zip);
                let mut file = zip.by_name(path).map_err(io::Error::other)?;
                let mut bytes = Vec::with_capacity(file.size() as usize);
                file.read_to_end(&mut bytes)?;
                Ok(bytes)
            }
            Archive::Dir(dir) => std::fs::read(dir.join(path)),
        }
    }
}

/// Locks jar `zip` for this thread, also after a panic of another one that held it.
fn locked(zip: &Mutex<ZipArchive<BufReader<File>>>) -> MutexGuard<'_, ZipArchive<BufReader<File>>> {
    zip.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Adds the paths ending in `suffix` under `dir`/`prefix` to `names`, relative to `dir`.
fn files_ending(dir: &Path, prefix: &str, suffix: &str, names: &mut Vec<String>) -> io::Result<()> {
    for entry in std::fs::read_dir(dir.join(prefix))? {
        let entry = entry?;
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            files_ending(dir, &format!("{name}/"), suffix, names)?;
        } else if name.ends_with(suffix) {
            names.push(name);
        }
    }
    Ok(())
}
