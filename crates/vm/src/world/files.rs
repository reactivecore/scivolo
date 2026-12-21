//! The NIR files behind the world: loading them and finding a definition's place in them.

use super::{LoadError, World};
use crate::classpath::Found;
use crate::member_table::Table;
use nir::{Caches, Global, GlobalId, Reader, StrId};
use rustc_hash::FxHashSet;
use std::borrow::Cow;
use std::collections::hash_map::Entry;
use std::path::Path;

/// A loaded NIR file, whose definitions decode on first use; with a member table, its index
/// is not decoded. `library` if the library or the VM has it.
pub struct File {
    pub data: Cow<'static, [u8]>,
    pub caches: Caches,
    pub table: Option<Table>,
    pub library: bool,
}

impl World {
    /// The file and offset of `g`'s definition, loading its owner's file first.
    pub fn place(&mut self, g: GlobalId) -> Result<Option<(u32, u32)>, LoadError> {
        let file = self.load(self.owner(g))?;
        if let Some(&place) = self.places.get(&g) {
            return Ok(Some(place));
        }
        let Some(table) = file.and_then(|f| self.files[f as usize].table) else { return Ok(None) };
        let offset = match *self.pool.global(g) {
            Global::Member(_, sig) => table.find(self.pool.str(sig)),
            _ => table.top(),
        };
        Ok(file.zip(offset).inspect(|&place| {
            self.places.insert(g, place);
        }))
    }

    /// The member table of top-level `top`'s file, if it has one.
    fn table(&mut self, top: GlobalId) -> Result<Option<Table>, LoadError> {
        Ok(self.load(top)?.and_then(|f| self.files[f as usize].table))
    }

    /// The members defined in the file of top-level `top`, in file order.
    pub fn members(&mut self, top: GlobalId) -> Result<&[GlobalId], LoadError> {
        if let Some(table) = self.table(top)?
            && !self.members.contains_key(&top)
        {
            let members = table.members().map(|(sig, _, _)| self.member(top, sig)).collect();
            self.members.insert(top, members);
        }
        Ok(self.members.get(&top).map_or(&[], Vec::as_slice))
    }

    /// The members of top-level `top` with a C name (`@extern` bindings and exported functions),
    /// in file order.
    pub fn extern_members(&mut self, top: GlobalId) -> Result<Vec<GlobalId>, LoadError> {
        self.members(top)?;
        let members = self.members.get(&top).map_or(&[][..], Vec::as_slice);
        let pool = &self.pool;
        Ok(members
            .iter()
            .copied()
            .filter(|&g| pool.member_sig(g).is_some_and(|s| s.starts_with('C')))
            .collect())
    }

    /// The members of top-level `top` that may be fields, in file order: the fields its member
    /// table lists, else all members.
    pub fn fields(&mut self, top: GlobalId) -> Result<Vec<GlobalId>, LoadError> {
        match self.table(top)? {
            Some(table) => {
                Ok(table.members().filter(|m| m.2).map(|(sig, _, _)| self.member(top, sig)).collect())
            }
            None => Ok(self.members(top)?.to_vec()),
        }
    }

    /// The file of top-level `top`, loaded on first use; `None` if the classpath has none or it
    /// cannot be read.
    fn load(&mut self, top: GlobalId) -> Result<Option<u32>, LoadError> {
        let Global::Top(name) = *self.pool.global(top) else {
            return Err(LoadError::Missing(self.name(top)));
        };
        if let Some(mismatch) = self.broken.get(&name) {
            return Err(LoadError::Overlay(mismatch.clone()));
        }
        if let Some(&file) = self.loaded.get(&name) {
            if file.is_none() {
                self.classpath.missed_again(self.pool.str(name));
            }
            return Ok(file);
        }
        self.loaded.insert(name, None);
        let text = self.pool.str(name).to_owned();
        let overlay = super::overlay::file(&text);
        let (on_classpath, overlay) = match overlay.is_some() && super::overlay::is_helper(&text) {
            true if super::overlay::is_dotty_name(&text) => {
                let own = self.classpath.find_in_roots(&text);
                let overlay = overlay.filter(|_| own.is_none());
                (own, overlay)
            }
            true => (None, overlay),
            false => (self.classpath.find(&text), overlay),
        };
        let (found, overlaid) = match (on_classpath, overlay) {
            (Some(found), overlay) => (found, overlay),
            (None, Some(data)) => (Found { data: Cow::Borrowed(data), table: None, library: true }, None),
            (None, None) => return Ok(None),
        };
        let file = self.index(name, text, found)?;
        if let Some(data) = overlaid {
            self.merge(top, data)?;
        }
        Ok(Some(file))
    }

    /// Adds NIR file `data` as the file of top-level `top`; an error if `top` was looked up or
    /// added before.
    pub fn add_file(&mut self, top: &str, data: Vec<u8>) -> Result<(), LoadError> {
        let name = StrId(self.pool.strings.intern_str(top));
        if self.loaded.contains_key(&name) || self.broken.contains_key(&name) {
            return Err(LoadError::Defined(top.to_owned()));
        }
        let found = Found { data: Cow::Owned(data), table: None, library: false };
        self.index(name, top.to_owned(), found).map(drop)
    }

    /// Adds directory `dir` to the classpath, before everything on it, and forgets the names
    /// looked up and not found, which it may define.
    pub fn add_classpath_first(&mut self, dir: &Path) -> std::io::Result<()> {
        self.classpath.add_first(dir)?;
        self.forget_missed();
        Ok(())
    }

    /// Leaves the definition of the top-level classes `names` to the provider of missing names
    /// (`Classpath::supersede`).
    pub fn supersede(&mut self, names: &std::collections::HashSet<String>) {
        self.classpath.supersede(names);
    }

    /// Forgets the names looked up and not found, which the classpath may define by now.
    pub fn forget_missed(&mut self) {
        self.loaded.retain(|_, f| f.is_some());
    }

    /// Forgets the top-level names `tops` and their members, whose files the classpath has new
    /// versions of by now; their next use loads those.
    pub fn forget_tops(&mut self, tops: &FxHashSet<GlobalId>) {
        let pool = &self.pool;
        let forgotten = |g: GlobalId| {
            let owner = match *pool.global(g) {
                Global::Member(owner, _) => owner,
                _ => g,
            };
            tops.contains(&owner)
        };
        self.places.retain(|&g, _| !forgotten(g));
        self.defns.retain(|&g, _| !forgotten(g));
        self.members.retain(|g, _| !tops.contains(g));
        for &top in tops {
            if let Global::Top(name) = *pool.global(top) {
                self.loaded.remove(&name);
            }
        }
    }

    /// Makes the loaded files of `tops`, dependencies the library image holds, the class path's.
    pub fn leave_library(&mut self, tops: &[String]) {
        for top in tops {
            let name = StrId(self.pool.strings.intern_str(top));
            if let Some(&Some(file)) = self.loaded.get(&name) {
                self.files[file as usize].library = false;
            }
        }
    }

    /// Lists the top-level names loaded from the class path, not the library's or the VM's own.
    pub fn loaded_class_path_tops(&self) -> impl Iterator<Item = &str> {
        let own = |file: Option<u32>| file.is_some_and(|f| !self.files[f as usize].library);
        self.loaded.iter().filter(move |&(_, &f)| own(f)).map(|(&name, _)| self.pool.str(name))
    }

    /// Determines whether top-level `top`'s file is the library's, or the VM's own; true for a
    /// name not loaded.
    pub fn of_library(&self, top: GlobalId) -> bool {
        self.loaded_file(top).is_none_or(|f| f.library)
    }

    /// Determines whether top-level `top`'s file is loaded and the library's, or the VM's own.
    pub fn is_loaded_library(&self, top: GlobalId) -> bool {
        self.loaded_file(top).is_some_and(|f| f.library)
    }

    /// The file of top-level `top`, if it is loaded.
    fn loaded_file(&self, top: GlobalId) -> Option<&File> {
        let Global::Top(name) = *self.pool.global(top) else { return None };
        self.loaded.get(&name).copied().flatten().map(|file| &self.files[file as usize])
    }

    /// Adds file `found` as the file of top-level name `name` (`text`), indexing its definitions
    /// unless it has a member table; of definitions with one name, the last counts (Scala
    /// Native's `Reach.lookup`).
    fn index(&mut self, name: StrId, text: String, found: Found) -> Result<u32, LoadError> {
        let Found { data, table, library } = found;
        let file = self.files.len() as u32;
        let mut caches = Caches::default();
        let mut reader = Reader::new(&data, &mut caches, &mut self.pool)
            .map_err(|e| LoadError::Corrupt(text.clone(), e))?;
        if table.is_none() {
            for (g, offset) in reader.index().map_err(|e| LoadError::Corrupt(text, e))? {
                match self.places.entry(g) {
                    Entry::Occupied(mut place) if place.get().0 == file => _ = place.insert((file, offset)),
                    Entry::Occupied(_) => {}
                    Entry::Vacant(place) => {
                        place.insert((file, offset));
                        if let Global::Member(owner, _) = *self.pool.global(g) {
                            self.members.entry(owner).or_default().push(g);
                        }
                    }
                }
            }
        }
        self.files.push(File { data, caches, table, library });
        self.loaded.insert(name, Some(file));
        Ok(file)
    }
}
