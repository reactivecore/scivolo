//! Opening a universe over the TASTy of jars or of a library image: its packages known, no file
//! read yet.

use super::{Defn, Error, Flags, Kind, Symbol, SymbolView, Universe, builtin};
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
            lowered_infos: Default::default(),
            other_phase: Default::default(),
            view: SymbolView::Typer,
            transformed: Default::default(),
            typer_hidden: Default::default(),
            gadt: Default::default(),
            parents: Default::default(),
            linearizations: Default::default(),
            this_types: Default::default(),
            declared_type_params: Default::default(),
            base_types: Default::default(),
            member_infos: Default::default(),
            meanings: Default::default(),
            deferred: Default::default(),
            with_inits: Default::default(),
            jvm_target: false,
            tasty_only: false,
            java_source_params: Default::default(),
            owners_before_lifting: Default::default(),
            scala2_classes: Default::default(),
            lifted: Default::default(),
            scala2_bridges: Default::default(),
            java_stubs: Default::default(),
            jdk: None,
            jdk_classes: Default::default(),
            class_file_misses: Default::default(),
            java_classes: None,
            classfile_classes: Default::default(),
            classfile_descriptors: Default::default(),
            classfile_enum_fields: Default::default(),
            classfile_nullness: Default::default(),
            classfile_annotations: Default::default(),
            repeatable_containers: Default::default(),
            signature_polymorphic: Default::default(),
            annotation_defaults: Default::default(),
            jdk_member_classes: Default::default(),
            jdk_parented: Default::default(),
            jdk_companion_classes: Default::default(),
            jdk_checked: Default::default(),
            self_types: Default::default(),
            annotations: Default::default(),
            annotation_strings: Default::default(),
            annotation_paths: Default::default(),
            annotation_metas: Default::default(),
            access_qualifiers: Default::default(),
            opaque_aliases: Default::default(),
            constructor_proxies: Default::default(),
            block_companions: Default::default(),
            opaques_elided: false,
            comparison_owner: None,
            owner_reads: 0,
            placeholder_reads: None,
            null_mode: Default::default(),
            checks_bounds_or_self_type: false,
            erased_array_depth: 0,
            erasure_exhausted: false,
            opaque_lifts: 0,
            javalib_sources: false,
            jdk_17_view: false,
            jdk_jars: 0..0,
            same_run_jar: None,
            earlier_run_entry: None,
            compiles_scala_library: false,
            stand_ins: Default::default(),
            resolving: 0,
            merging_bases: Default::default(),
            base_type_cuts: 0,
            cyclic_base_class: None,
            defn: Defn::PENDING,
            binders: 0,
            lambda_variances: Default::default(),
            structural_lambdas: Default::default(),
            unions: Default::default(),
            joint_members: Default::default(),
            subtype_steps: 0,
            reducing: 0,
            reductions_left: 0,
            reductions_exhausted: false,
            refining: Vec::new(),
            alias_depth: 0,
            aliases_exhausted: false,
            subtypes_exhausted: false,
            wildcard_aliasing: Vec::new(),
            match_type_rules: crate::MatchTypeRules::Spec,
            distributes_and: true,
            keeps_captures: false,
            following_eta_alias: false,
            scala2_erasure: false,
            pseudo_unions: false,
            scala_js: false,
        };
        let root = u.define(Symbol {
            name: String::new(),
            kind: Kind::Package,
            owner: None,
            flags: Flags::default(),
            target: None,
            is_extern: false,
            derived: false,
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
