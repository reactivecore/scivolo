//! Every definition loaded so far, found by global name; files load on first use.

mod files;
mod overlay;

use crate::classpath::Classpath;
use files::File;
use nir::{Attr, Defn, Global, GlobalId, Pool, Reader, StrId, TypeId};
use rustc_hash::FxHashMap;
use std::rc::Rc;

pub struct World {
    pub pool: Pool,
    classpath: Classpath,
    /// The file of each top-level name looked up so far, `None` if it has none.
    loaded: FxHashMap<StrId, Option<u32>>,
    files: Vec<File>,
    /// Where each definition found so far is: its file and its offset there.
    places: FxHashMap<GlobalId, (u32, u32)>,
    defns: FxHashMap<GlobalId, Rc<Defn>>,
    members: FxHashMap<GlobalId, Vec<GlobalId>>,
    /// Top-level names whose overlay does not match the library, with the mismatch.
    broken: FxHashMap<StrId, String>,
}

#[derive(Debug)]
pub enum LoadError {
    Missing(String),
    Corrupt(String, nir::Error),
    /// An overlay member the library does not match.
    Overlay(String),
    /// A file added for a top-level name already looked up or added.
    Defined(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Missing(name) => write!(f, "no definition of {name} on the classpath"),
            LoadError::Corrupt(name, e) => write!(f, "{name}: {e}"),
            LoadError::Overlay(what) => write!(f, "overlay: {what}"),
            LoadError::Defined(name) => write!(f, "{name} is already defined"),
        }
    }
}

impl World {
    pub fn new(classpath: Classpath) -> Self {
        Self {
            pool: Pool::default(),
            classpath,
            loaded: FxHashMap::default(),
            files: Vec::new(),
            places: FxHashMap::default(),
            defns: FxHashMap::default(),
            members: FxHashMap::default(),
            broken: FxHashMap::default(),
        }
    }

    pub fn top(&mut self, name: &str) -> GlobalId {
        let s = StrId(self.pool.strings.intern_str(name));
        GlobalId(self.pool.globals.intern(Global::Top(s)))
    }

    pub fn member(&mut self, owner: GlobalId, sig: &str) -> GlobalId {
        let s = StrId(self.pool.strings.intern_str(sig));
        GlobalId(self.pool.globals.intern(Global::Member(owner, s)))
    }

    /// Adds directory or jar `path` to the classpath, before the library; its top-level
    /// names must not have been looked up.
    pub fn add_classpath(&mut self, path: &std::path::Path) -> std::io::Result<()> {
        self.classpath.add(path)
    }

    /// Asks `missing` for the NIR files of the top-level names no classpath root defines, also
    /// those looked up before and not found.
    pub fn set_missing(&mut self, missing: Box<dyn crate::MissingClasses>) {
        self.classpath.set_missing(missing);
        self.forget_missed();
    }

    /// Takes the refusals the provider of missing names recorded since the last call.
    pub fn take_missing_refusals(&mut self) -> Vec<String> {
        self.classpath.take_missing_refusals()
    }

    /// The refusal the provider of missing names recorded for the file of class `name`.
    pub fn missing_refusal(&self, name: &str) -> Option<String> {
        self.classpath.missing_refusal(name)
    }

    /// The files the provider of missing names defers.
    pub fn deferred_missing(&self) -> Vec<String> {
        self.classpath.deferred_missing()
    }

    /// Supplies the provider of missing names with the NIR files of its deferred file `file`, or
    /// why it has none, and the names `unresolved` it refers to that nothing defines; forgets the
    /// names looked up and not found, which it may now define.
    pub fn supply_missing(
        &mut self,
        file: &str,
        lowered: Result<Vec<(String, Vec<u8>)>, String>,
        unresolved: Vec<String>,
    ) {
        self.classpath.supply_missing(file, lowered, unresolved);
        self.forget_missed();
    }

    /// Lists the files of the provider of missing names that refer to names nothing defines, each
    /// with those names (`MissingClasses::unresolved`).
    pub fn unresolved_missing(&self) -> &[(String, Vec<String>)] {
        self.classpath.unresolved_missing()
    }

    /// Whether a directory or jar before the library has a NIR file in one of `packages`.
    pub fn shadows(&mut self, packages: &[&str]) -> bool {
        self.classpath.shadows(packages)
    }

    /// The top-level names before the library whose NIR files have entry points, sorted.
    pub fn entry_point_tops(&mut self) -> Vec<String> {
        self.classpath.entry_point_tops()
    }

    /// Lists the top-level names of the library image's NIR files that have entry points, sorted.
    pub fn library_entry_point_tops(&self) -> Vec<String> {
        self.classpath.library_entry_point_tops()
    }

    /// Lists the top-level names of the NIR files in the directories before the library, sorted.
    pub fn own_dir_tops(&self) -> Vec<String> {
        self.classpath.own_dir_tops()
    }

    /// The top-level names on the classpath that end in `suffix`.
    pub fn tops_ending(&mut self, suffix: &str) -> Vec<String> {
        self.classpath.tops_ending(suffix)
    }

    /// The classpath's resource files as root index and path, see `Classpath::resources`.
    pub fn resources(&mut self) -> Vec<(usize, String)> {
        self.classpath.resources()
    }

    /// The services with `META-INF/services` files on the classpath.
    pub fn services(&mut self) -> Vec<String> {
        self.classpath.services()
    }

    /// The contents of resource `rel` in classpath root `root`.
    pub fn resource(&mut self, root: usize, rel: &str) -> Option<Vec<u8>> {
        self.classpath.read_at(root, rel)
    }

    /// The contents of file `rel` in each classpath directory and jar that has one.
    pub fn classpath_files(&mut self, rel: &str) -> Vec<Vec<u8>> {
        self.classpath.all(rel)
    }

    pub fn owner(&self, g: GlobalId) -> GlobalId {
        match self.pool.global(g) {
            Global::Member(owner, _) => *owner,
            _ => g,
        }
    }

    pub fn name(&self, g: GlobalId) -> String {
        nir::show::global(&self.pool, g, true)
    }

    /// The definition of `g`, loading its file and decoding it on first use.
    pub fn defn(&mut self, g: GlobalId) -> Result<Rc<Defn>, LoadError> {
        if let Some(d) = self.defns.get(&g) {
            return Ok(d.clone());
        }
        let defn = Rc::new(self.read(g, |r, offset| {
            r.debug_info = false;
            r.defn_at(offset)
        })?);
        self.defns.insert(g, defn.clone());
        Ok(defn)
    }

    /// Adds `defn`, which no file defines, under its name.
    pub fn define(&mut self, defn: Defn) {
        self.defns.insert(defn.name, Rc::new(defn));
    }

    /// The type and attributes of member `g` if it is a `var`, without decoding it whole.
    pub fn var(&mut self, g: GlobalId) -> Result<Option<(TypeId, Vec<Attr>)>, LoadError> {
        self.read(g, |r, offset| r.var_at(offset))
    }

    /// What `f` reads with a reader of `g`'s file, given `g`'s offset in it.
    fn read<T>(
        &mut self,
        g: GlobalId,
        f: impl FnOnce(&mut Reader, u32) -> nir::Result<T>,
    ) -> Result<T, LoadError> {
        let Some((file, offset)) = self.place(g)? else {
            return Err(LoadError::Missing(self.pool.top_name(g).to_owned()));
        };
        let file = &mut self.files[file as usize];
        Reader::resume(&file.data, &mut file.caches, &mut self.pool)
            .and_then(|mut r| f(&mut r, offset))
            .map_err(|e| LoadError::Corrupt(self.pool.top_name(g).to_owned(), e))
    }
}
