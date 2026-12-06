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
            meanings: self.meanings.clone(),
            declared_type_params: self.declared_type_params.clone(),
            deferred: self.deferred.clone(),
            with_inits: self.with_inits.clone(),
            modes: self.modes,
            java_source_params: self.java_source_params.clone(),
            scala2_classes: self.scala2_classes.clone(),
            scala2_bridges: self.scala2_bridges.clone(),
            loaders: self.loaders.clone(),
            self_types: self.self_types.clone(),
            annotations: self.annotations.clone(),
            opaque_aliases: self.opaque_aliases.clone(),
            constructor_proxies: self.constructor_proxies.clone(),
            block_companions: self.block_companions.clone(),
            comparison_owner: self.comparison_owner,
            owner_reads: self.owner_reads,
            placeholder_reads: None,
            checking_memo: self.checking_memo,
            budgets: self.budgets,
            class_path: self.class_path.clone(),
            stand_ins: self.stand_ins.clone(),
            resolving: self.resolving,
            merging_bases: self.merging_bases.clone(),
            cyclic_base_class: self.cyclic_base_class,
            defn: self.defn,
            binders: self.binders,
            lambda_variances: self.lambda_variances.clone(),
            structural_lambdas: self.structural_lambdas.clone(),
            unions: Default::default(),
            joint_members: self.joint_members.clone(),
            reducing: self.reducing,
            refining: self.refining.clone(),
            wildcard_aliasing: self.wildcard_aliasing.clone(),
        }
    }
}
