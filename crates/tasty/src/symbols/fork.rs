use super::Universe;

impl Universe {
    /// Returns a fork of this universe (ADR 0147): it sees the symbols, types, loaded files, infos
    /// and memos so far, and what it adds or changes (symbols and types with ids above this
    /// universe's, library files it loads, infos, memos) stays its own. Two forks, or a fork and
    /// this universe, give their new symbols, types and files the same ids, so an id one makes
    /// must never reach the other. The unions a fork balances start empty; the library's jars and
    /// the JDK's class files are read through the same readers.
    pub fn fork(&self) -> Universe {
        Universe {
            library: self.library.clone(),
            symbols: self.symbols.fork(),
            packages: self.packages.clone(),
            pending: self.pending.clone(),
            pending_stems: self.pending_stems.clone(),
            package_objects: self.package_objects.clone(),
            files: self.files.fork(),
            by_tree: self.by_tree.clone(),
            by_name: self.by_name.clone(),
            resolved: self.resolved.clone(),
            generation: self.generation,
            erasures: self.erasures.clone(),
            targeted: self.targeted.clone(),
            types: self.types.fork(),
            infos: self.infos.clone(),
            nullified_infos: self.nullified_infos.clone(),
            phases: self.phases.clone(),
            gadt: self.gadt.clone(),
            parents: self.parents.clone(),
            linearizations: self.linearizations.clone(),
            this_types: self.this_types.clone(),
            base_types: self.base_types.clone(),
            member_infos: self.member_infos.clone(),
            refinements: self.refinements.clone(),
            meanings: self.meanings.clone(),
            declared_type_params: self.declared_type_params.clone(),
            outside: self.outside.clone(),
            modes: self.modes,
            loaders: self.loaders.clone(),
            self_types: self.self_types.clone(),
            annotations: self.annotations.clone(),
            made_companions: self.made_companions.clone(),
            dependencies: self.dependencies.fork(),
            budgets: self.budgets,
            profile: Default::default(),
            class_path: self.class_path.clone(),
            stand_ins: self.stand_ins.clone(),
            resolving: self.resolving,
            resolving_bounds: self.resolving_bounds.clone(),
            unresolved: self.unresolved.clone(),
            merging_bases: self.merging_bases.clone(),
            cyclic_base_class: self.cyclic_base_class,
            defn: self.defn,
            binders: self.binders,
            unions: Default::default(),
            joint_members: self.joint_members.clone(),
            reducing: self.reducing,
            refining: self.refining.clone(),
            meeting: self.meeting.clone(),
            pending_meets: self.pending_meets,
            wildcard_aliasing: self.wildcard_aliasing.clone(),
            completing_parents: self.completing_parents.clone(),
            source_children: self.source_children.clone(),
            children_queried: self.children_queried.clone(),
            typed_units: self.typed_units,
            super_accessors: self.super_accessors.clone(),
            stable_paths: self.stable_paths.clone(),
        }
    }
}
