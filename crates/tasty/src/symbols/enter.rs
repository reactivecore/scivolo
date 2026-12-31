//! Entering the symbols a top-level file defines: from the library image's symbol table of the
//! file if it has one, else from the decoded file.

use super::defn::STRING_CONTEXT;
use super::entries::{Entry, entries};
use super::loaded::{Decoded, Loaded};
use super::{Error, FileId, Kind, Symbol, SymbolId, Universe, table};
use crate::NodeId;
use crate::tags::{ERASED, INLINE, MACRO};
use names::tpnme;

impl Universe {
    /// Loads the file at `path` and enters its symbols, and the JDK's declarations over them.
    pub fn load(&mut self, path: &str) -> Result<(), Error> {
        let (file, entries) = self.read_entries(path)?;
        self.enter_entries(file, entries);
        self.load_jdk_declarations(path)
    }

    /// Loads the file at `path` and the entries of the symbols it defines.
    pub fn read_entries(&mut self, path: &str) -> Result<(FileId, Vec<Entry>), Error> {
        let (bytes, table) = self.library.read(path).map_err(|e| Error::Io(path.to_owned(), e))?;
        let (loaded, entries) = match table.and_then(table::decode) {
            Some((scala2, entries)) => {
                let entered = entries.iter().map(|e| (e.tree, e.tree_tag())).collect();
                (Loaded::undecoded(path, bytes, scala2, entered), entries)
            }
            None => {
                let decoded = Decoded::parse(&bytes).map_err(|e| Error::Corrupt(path.to_owned(), e))?;
                let entries = entries(&decoded);
                (Loaded::decoded_now(path, bytes, decoded), entries)
            }
        };
        Ok((self.push_loaded(loaded), entries))
    }

    /// Loads the TASTy of a pickled quote, which enters no symbols; its trees are the quote's.
    pub fn load_quote(&mut self, bytes: Vec<u8>) -> Result<FileId, Error> {
        let path = "<quote>";
        let decoded = Decoded::parse(&bytes).map_err(|e| Error::Corrupt(path.to_owned(), e))?;
        Ok(self.push_loaded(Loaded::decoded_now(path, bytes.into(), decoded)))
    }

    /// Enters `entries` of loaded file `file`, each into the symbol of its owner entry; a Scala 2
    /// macro defined in Scala 3 is defined with its class as owner but not entered into it
    /// (dotty's `isScala2MacroDefinedInScala3`), but in `StringContext`.
    fn enter_entries(&mut self, file: FileId, entries: Vec<Entry>) {
        let mut ids: Vec<SymbolId> = Vec::with_capacity(entries.len());
        for e in entries {
            let owner = e.owner.map_or(self.root(), |o| ids[o as usize]);
            let Some(kind) = e.kind else {
                ids.push(self.enter_package(&e.name));
                continue;
            };
            let (owner, name) = self.jdk_renamed(owner, e.name);
            let scala2_macro = e.flags.has(MACRO) && e.flags.has(ERASED) && !e.flags.has(INLINE);
            let hidden = scala2_macro && self.is_class(owner) && self.full_name(owner) != STRING_CONTEXT;
            let id = self.define(Symbol {
                name,
                kind,
                owner: Some(owner),
                flags: e.flags,
                target: e.target,
                is_extern: e.is_extern,
                name_kind: e.name_kind,
                decls: Vec::new(),
                tree: Some((file, e.tree)),
            });
            if hidden {
                self.unenter(id);
            }
            ids.push(id);
        }
    }

    /// The symbol the definition at `id` of loaded file `file` defines, if it is entered.
    pub fn defined_at(&self, file: FileId, id: NodeId) -> Option<SymbolId> {
        self.by_tree.get(&(file, id)).copied()
    }

    /// Finds the method whose type parameters the polymorphic type of binder `binder` read from a
    /// loaded file binds: the owner of the first.
    pub fn method_of_binder(&self, binder: crate::Binder) -> Option<SymbolId> {
        if !self.is_file_binder(binder) {
            return None;
        }
        let first = self.file(binder.0).0.at(binder.1)?;
        self.symbol(self.defined_at(binder.0, first)?).owner
    }

    /// Loads file `path` of the library, e.g. `a/B.tasty`, unless it is loaded, and gives its id;
    /// `None` if the library has no such file.
    pub fn load_file(&mut self, path: &str) -> Result<Option<FileId>, Error> {
        let loaded = |u: &Self| u.loaded_ids().find(|&f| u.loaded(f).path == path);
        if let Some(file) = loaded(self) {
            return Ok(Some(file));
        }
        let pending = self.pending.iter().find(|(_, files)| files.iter().any(|(_, p)| p == path));
        let Some(pkg) = pending.map(|(&pkg, _)| pkg) else { return Ok(None) };
        let stem = path.rsplit('/').next().and_then(|n| n.strip_suffix(".tasty")).unwrap_or(path).to_owned();
        self.load_pending(pkg, |s| s == stem)?;
        Ok(loaded(self))
    }

    /// Lists the `.tasty` paths of jar `jar` of the library, sorted.
    pub fn tasty_paths(&self, jar: usize) -> Vec<String> {
        self.library.tasty_paths(jar)
    }

    /// Whether loaded file `file` has attribute flag `tag` (`file::attribute_name`).
    pub fn has_attribute(&self, file: FileId, tag: u8) -> bool {
        let attributes = crate::Tasty::parse(&self.loaded(file).bytes).and_then(|t| t.attributes());
        attributes.is_ok_and(|a| a.iter().any(|a| matches!(a, crate::Attribute::Flag(f) if *f == tag)))
    }

    /// How many loaded files have had their trees decoded.
    pub fn decoded_files(&self) -> usize {
        self.loaded_ids().filter(|&f| self.loaded(f).is_decoded()).count()
    }

    /// The owner and name of a definition named `name` in `owner`: its JDK package and name if
    /// Scala Native defines it under another name.
    pub fn jdk_renamed(&mut self, owner: SymbolId, name: String) -> (SymbolId, String) {
        if !name.starts_with('_') {
            return (owner, name);
        }
        if self.symbol(owner).kind != Kind::Package {
            let renamed = (self.symbol(owner).name == tpnme::OBJECT)
                .then(|| super::jdk::jdk_member(&self.full_name(owner), &name))
                .flatten();
            return (owner, renamed.unwrap_or(name));
        }
        let pkg = self.full_name(owner);
        if self.keeps_defined_name(&pkg, &name) {
            return (owner, name);
        }
        match super::jdk::jdk_name(&pkg, &name) {
            Some((pkg, jdk)) => (self.enter_package(pkg), jdk),
            None => (owner, name),
        }
    }
}
