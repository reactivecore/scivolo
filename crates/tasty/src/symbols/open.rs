//! Opening a universe over the TASTy of jars or of a library image: its packages known, no file
//! read yet.

use super::{Defn, Error, Flags, Kind, Symbol, Universe, builtin};
use crate::library::Library;
use crate::types::Types;
use libimage::Image;
use rustc_hash::FxHashMap;
use std::path::PathBuf;
use std::sync::Arc;

impl Universe {
    /// The universe of the TASTy files in `jars`.
    pub fn open(jars: &[PathBuf]) -> Result<Self, Error> {
        let library = Library::open(jars).map_err(|e| Error::Io(format!("{jars:?}"), e))?;
        Ok(Self::of(library))
    }

    /// The universe of the TASTy files in library image `image`.
    pub fn open_image(image: &'static Image) -> Self {
        Self::of(Library::Image(image))
    }

    /// The universe of no library: its builtins only.
    pub fn empty() -> Self {
        Self::of(Library::Jars { jars: Vec::new(), files: FxHashMap::default() })
    }

    fn of(library: Library) -> Self {
        let mut u = Self {
            library: Arc::new(library),
            symbols: super::arena::Symbols::default(),
            packages: Default::default(),
            pending: Default::default(),
            pending_stems: Default::default(),
            package_objects: Default::default(),
            files: Default::default(),
            by_tree: Default::default(),
            by_name: Default::default(),
            resolved: Default::default(),
            generation: 0,
            erasures: Default::default(),
            targeted: Default::default(),
            types: Types::default(),
            infos: Default::default(),
            nullified_infos: Default::default(),
            phases: Default::default(),
            gadt: Default::default(),
            parents: Default::default(),
            linearizations: Default::default(),
            this_types: Default::default(),
            declared_type_params: Default::default(),
            base_types: Default::default(),
            member_infos: Default::default(),
            refinements: Default::default(),
            meanings: Default::default(),
            outside: Default::default(),
            modes: Default::default(),
            loaders: Default::default(),
            self_types: Default::default(),
            annotations: Default::default(),
            made_companions: Default::default(),
            dependencies: Default::default(),
            budgets: Default::default(),
            profile: Default::default(),
            class_path: Default::default(),
            stand_ins: Default::default(),
            resolving: 0,
            resolving_bounds: Vec::new(),
            unresolved: Default::default(),
            merging_bases: Default::default(),
            cyclic_base_class: None,
            defn: Defn::PENDING,
            binders: 0,
            unions: Default::default(),
            joint_members: Default::default(),
            reducing: 0,
            refining: Vec::new(),
            meeting: Vec::new(),
            pending_meets: 0,
            wildcard_aliasing: Vec::new(),
            completing_parents: Vec::new(),
            source_children: Default::default(),
            children_queried: Default::default(),
            typed_units: 0,
            super_accessors: Default::default(),
            stable_paths: Default::default(),
        };
        let root = u.define(Symbol {
            name: String::new(),
            kind: Kind::Package,
            owner: None,
            flags: Flags::default(),
            target: None,
            is_extern: false,
            name_kind: crate::NameKind::Simple,
            decls: Vec::new(),
            tree: None,
        });
        u.packages.insert(String::new(), root);
        let table = u.library.package_table();
        for line in table.lines() {
            let mut fields = line.split('\t');
            let (Some(pkg), Some(stem), Some(path)) = (fields.next(), fields.next(), fields.next()) else {
                continue;
            };
            let pkg = u.enter_package(pkg);
            u.pending.get_or_insert_with(pkg, Vec::new).push((stem.to_owned(), path.to_owned()));
        }
        u.defn = builtin::enter(&mut u);
        u
    }
}
