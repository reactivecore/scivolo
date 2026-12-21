//! Finds the `.nir` file of a top-level name in directories, jars and the library image.

mod entries;
mod missing;
mod shadow;
mod superseded;

pub use missing::MissingClasses;
pub use superseded::is_defined_in;

use crate::member_table::Table;
use libimage::Image;
use std::borrow::Cow;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

enum Root {
    Dir(PathBuf),
    Jar(ZipArchive<File>),
    /// Mapped for the rest of the process, so its files are borrowed without copying.
    Image(&'static Image),
}

pub struct Classpath {
    roots: Vec<Root>,
    /// How many roots come before the library's.
    own: usize,
    /// Files of directories read by `entry_point_tops`, by path, until `find` takes them.
    read_ahead: rustc_hash::FxHashMap<String, Vec<u8>>,
    /// Asked for the top-level names no root defines.
    missing: Option<Box<dyn MissingClasses>>,
    /// The top-level classes whose files in the roots before the library's are older versions.
    superseded: std::collections::HashSet<String>,
}

impl Classpath {
    pub fn open(paths: &[PathBuf]) -> io::Result<Self> {
        let roots: Vec<Root> = paths
            .iter()
            .map(|p| match p.is_dir() {
                true => Ok(Root::Dir(p.clone())),
                false => ZipArchive::new(File::open(p)?).map(Root::Jar).map_err(io::Error::other),
            })
            .collect::<io::Result<_>>()?;
        let (own, read_ahead, superseded) = (roots.len(), Default::default(), Default::default());
        Ok(Self { own, roots, read_ahead, missing: None, superseded })
    }

    /// `paths`, then the library files of `image`.
    pub fn with_image(paths: &[PathBuf], image: &'static Image) -> io::Result<Self> {
        let mut classpath = Self::open(paths)?;
        classpath.roots.push(Root::Image(image));
        Ok(classpath)
    }

    /// `paths`, then the library jars `jars`.
    pub fn with_jars(paths: &[PathBuf], jars: &[PathBuf]) -> io::Result<Self> {
        Ok(Self { own: paths.len(), ..Self::open(&[paths, jars].concat())? })
    }

    /// Adds directory or jar `path` before the library.
    pub fn add(&mut self, path: &Path) -> io::Result<()> {
        for root in Self::open(&[path.to_owned()])?.roots {
            self.roots.insert(self.own, root);
            self.own += 1;
        }
        Ok(())
    }

    /// Adds directory or jar `path` before everything on the classpath.
    pub fn add_first(&mut self, path: &Path) -> io::Result<()> {
        let added = Self::open(&[path.to_owned()])?;
        self.own += added.own;
        self.roots.splice(0..0, added.roots);
        Ok(())
    }

    /// The distinct top-level names defined on the classpath that end in `suffix`, sorted.
    pub fn tops_ending(&mut self, suffix: &str) -> Vec<String> {
        let file_suffix = format!("{suffix}.nir");
        let mut files = Vec::new();
        keep_errno(|| {
            for root in &mut self.roots {
                match root {
                    Root::Dir(dir) => walk(dir, dir, &mut files),
                    Root::Jar(zip) => files.extend(zip.file_names().flatten().map(Cow::into_owned)),
                    Root::Image(image) => {
                        files.extend(image.names().filter(|n| n.ends_with(&file_suffix)).map(str::to_owned))
                    }
                }
            }
        });
        let mut tops: Vec<String> = files
            .iter()
            .filter_map(|f| f.strip_suffix(".nir").filter(|_| f.ends_with(&file_suffix)))
            .map(|f| f.replace('/', "."))
            .collect();
        tops.sort();
        tops.dedup();
        tops
    }

    /// The resource files of the directories and jars, as root index and path; the first of
    /// equal paths wins. Left out, as Scala Native's resource embedding leaves them out:
    /// `META-INF/`, `scala-native/`, license and build files, classes, NIR, TASTy, sources.
    pub fn resources(&mut self) -> Vec<(usize, String)> {
        let mut seen = std::collections::HashSet::new();
        self.file_names().into_iter().filter(|(_, n)| is_resource(n) && seen.insert(n.clone())).collect()
    }

    /// The services the directories' and jars' `META-INF/services` files name.
    pub fn services(&mut self) -> Vec<String> {
        let names = self.file_names().into_iter();
        let mut out: Vec<String> =
            names.filter_map(|(_, n)| n.strip_prefix("META-INF/services/").map(str::to_owned)).collect();
        out.sort();
        out.dedup();
        out
    }

    /// The files of the directories and jars, as root index and path.
    fn file_names(&mut self) -> Vec<(usize, String)> {
        let mut out = Vec::new();
        keep_errno(|| {
            for (i, root) in self.roots.iter_mut().enumerate() {
                let mut names = Vec::new();
                match root {
                    Root::Dir(dir) => walk(dir, dir, &mut names),
                    Root::Jar(zip) => names.extend(
                        zip.file_names().flatten().filter(|n| !n.ends_with('/')).map(Cow::into_owned),
                    ),
                    Root::Image(_) => continue,
                }
                out.extend(names.into_iter().map(|n| (i, n)));
            }
        });
        out
    }

    /// The contents of file `rel` in root `root`, one of `resources`.
    pub fn read_at(&mut self, root: usize, rel: &str) -> Option<Vec<u8>> {
        keep_errno(|| read(self.roots.get_mut(root)?, rel))
    }

    /// The contents of file `rel` in each directory and jar that has one, in classpath order.
    pub fn all(&mut self, rel: &str) -> Vec<Vec<u8>> {
        keep_errno(|| {
            self.roots
                .iter_mut()
                .filter(|r| !matches!(r, Root::Image(_)))
                .filter_map(|r| read(r, rel))
                .collect()
        })
    }

    /// Finds the file defining `top`, e.g. `scala.Predef$` → `scala/Predef$.nir`, in the roots,
    /// else from the provider of missing names.
    pub fn find(&mut self, top: &str) -> Option<Found> {
        self.find_in_roots(top).or_else(|| {
            let data = keep_errno(|| self.missing.as_mut()?.nir(top))?;
            Some(Found { data: Cow::Owned(data), table: None, library: false })
        })
    }

    /// Finds the file defining `top` in the roots, those before the library left out if it is
    /// superseded.
    pub fn find_in_roots(&mut self, top: &str) -> Option<Found> {
        let rel = format!("{}.nir", top.replace('.', "/"));
        let superseded = is_defined_in(top, &self.superseded);
        if let Some(data) = self.read_ahead.remove(&rel).filter(|_| !superseded) {
            return Some(Found { data: Cow::Owned(data), table: None, library: false });
        }
        let own = self.own;
        let first = if superseded { own } else { 0 };
        keep_errno(|| {
            self.roots.iter_mut().enumerate().skip(first).find_map(|(i, root)| {
                let (data, table) = match root {
                    Root::Image(image) => {
                        image.find(&rel).map(|(data, table)| (Cow::Borrowed(data), table.map(Table)))?
                    }
                    root => (Cow::Owned(read(root, &rel)?), None),
                };
                Some(Found { data, table, library: i >= own })
            })
        })
    }
}

/// The file defining a top-level name: its bytes, its member table if it has one, and whether
/// it is the library's rather than of a root before it or of the provider of missing names.
pub struct Found {
    pub data: Cow<'static, [u8]>,
    pub table: Option<Table>,
    pub library: bool,
}

/// `f`, leaving C's `errno` as it was.
fn keep_errno<T>(f: impl FnOnce() -> T) -> T {
    let errno = crate::natives::errno();
    let out = f();
    crate::natives::set_errno(errno);
    out
}

/// The paths of the files under `dir`, relative to `base` and `/`-separated, not following
/// symbolic links.
fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let (path, is_dir) = (entry.path(), entry.file_type().is_ok_and(|t| t.is_dir()));
        if is_dir {
            walk(base, &path, out);
        } else if let Ok(rel) = path.strip_prefix(base) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

fn is_resource(rel: &str) -> bool {
    const META: [&str; 6] =
        ["LICENSE", "NOTICE", "CONTRIBUTING", "library.properties", "BUILD", "rootdoc.txt"];
    const SOURCES: [&str; 6] = [".class", ".tasty", ".nir", ".jar", ".scala", ".java"];
    !(rel.starts_with("META-INF/")
        || rel.starts_with("scala-native/")
        || META.contains(&rel)
        || SOURCES.iter().any(|ext| rel.ends_with(ext)))
}

fn read(root: &mut Root, rel: &str) -> Option<Vec<u8>> {
    match root {
        Root::Dir(dir) => std::fs::read(Path::new(dir).join(rel)).ok(),
        Root::Jar(zip) => {
            let mut file = zip.by_name(rel).ok()?;
            let mut data = Vec::with_capacity(file.size() as usize);
            file.read_to_end(&mut data).ok()?;
            Some(data)
        }
        Root::Image(image) => image.find(rel).map(|(data, _)| data.to_vec()),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Finds the library jars in `ref/libs`, Scala Native's in the version the VM runs; `None`
    /// outside CI when there are none.
    pub fn library_jars() -> Option<Vec<PathBuf>> {
        let libs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref/libs");
        let Ok(entries) = std::fs::read_dir(&libs) else {
            assert!(std::env::var_os("CI").is_none(), "ref/libs missing: run `just fetch-libs`");
            return None;
        };
        let pinned = |p: &str| {
            !p.contains("_native0.5_3-") || p.ends_with(&format!("{}.jar", crate::linktime::RUNTIME_VERSION))
        };
        let jars = entries.flatten().map(|e| e.path());
        Some(
            jars.filter(|p| p.extension().is_some_and(|e| e == "jar") && pinned(&p.to_string_lossy()))
                .collect(),
        )
    }
}
