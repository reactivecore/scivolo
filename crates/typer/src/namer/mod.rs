// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! Entering the symbols of definitions before their statements are typed (dotty's `Namer`).

mod annotation_placement;
mod annotation_trees;
mod annotations;
mod base_types;
pub(crate) mod block_companions;
mod check_static;
mod checked_refs;
pub(crate) mod checks;
mod complete;
pub(crate) mod completion_cycles;
mod cyclic_errors;
mod cyclic_inherited;
mod def_names;
mod defaults;
pub(crate) mod deprecated_names;
mod double_definitions;
mod erased;
mod export_annotations;
mod export_clashes;
mod export_members;
mod export_order;
mod export_paths;
mod export_types;
pub(crate) mod exports;
mod forwarders;
mod implicit_types;
mod inferred_members;
mod inferred_result;
mod inheritance;
mod inherited;
mod inline_checks;
mod into;
mod java_annotation_args;
mod java_source_annotations;
mod modifier_errors;
mod module_vals;
pub(crate) mod native_methods;
mod nested_classes;
mod non_cyclic;
mod opaque_cycles;
mod package_private;
mod param_infos;
mod params;
pub(crate) mod private_leaks;
mod provisional;
pub(crate) mod replaced_members;
mod scala2_parents;
mod split_companions;
mod target_names;
mod toplevel_conflicts;
mod tracked_members;
mod value_classes;
mod written_parents;
mod written_types;

use crate::ctx::{Ctx, Level};
use crate::symbols::Completion;
use crate::typer::Typer;
use names::{name_kinds, nme};
use syntax::ast::flags::{self as f, FlagSet};
use syntax::ast::{NodeId, Tree};
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Enters the symbols `stats` define in `ctx`'s owner and, if it is a scope, in its level;
    /// each import opens a level the statements after it are completed in.
    pub fn index(&mut self, stats: &[NodeId], mut ctx: Ctx) {
        let mut scoped = Vec::new();
        for &stat in stats {
            match *self.ast.tree(stat) {
                Tree::Import { .. } => {
                    ctx.level = self.import_level(stat, ctx);
                    continue;
                }
                Tree::PackageDef { pid, stats } => {
                    self.check_package_clause(pid, ctx.owner);
                    let pkg = self.typed_pid(pid, ctx.owner).and_then(|p| self.tpd.sym(p));
                    if let Some(pkg) = pkg {
                        let level = self.levels.push(Some(ctx.level), Level::Members(pkg));
                        self.scope_levels.packages.insert(stat, level);
                        let stat_ids = self.ast.items(stats).to_vec();
                        self.index(&stat_ids, Ctx { owner: pkg, level, ..ctx });
                    }
                    continue;
                }
                _ => {}
            }
            self.enter_uniques(stat);
            if let Some(sym) = self.create_symbol(stat, ctx)
                && let Some(scope) = self.levels.def_scope(ctx.level)
                && matches!(self.levels.get(scope), Level::Scope(_))
            {
                let name = self.u.symbol(sym).name.clone();
                self.levels.enter(scope, &name, sym);
                scoped.push(sym);
            }
        }
        block_companions::pair(self.u, &scoped);
    }

    /// The context of the statements after `stat`: the level of an import, else `ctx`.
    pub fn after_stat(&self, stat: NodeId, ctx: Ctx) -> Ctx {
        match self.scope_levels.imports.get(&stat) {
            Some(&level) => Ctx { level, ..ctx },
            None => ctx,
        }
    }

    /// The symbol definition `tree` defines, completed later in `ctx` (dotty's `createSymbol`).
    fn create_symbol(&mut self, tree: NodeId, ctx: Ctx) -> Option<SymbolId> {
        let (name, mods, kind, extra) = match *self.ast.tree(tree) {
            Tree::ValDef { name, mods, rhs, .. } => {
                let m = self.ast.modifiers(mods).flags;
                (name, mods, Kind::Val, self.val_deferred_flags(rhs, m, ctx))
            }
            Tree::DefDef { name, mods, rhs, .. } => {
                let constructor = self.text(name.name) == nme::CONSTRUCTOR;
                let param = self.ast.modifiers(mods).flags.is(f::PARAM_ACCESSOR);
                let deferred = rhs.is_none() && !constructor && !param;
                (name, mods, Kind::Def, if deferred { f::METHOD.or(f::DEFERRED) } else { f::METHOD })
            }
            Tree::TypeDef { name, mods, rhs } if matches!(self.ast.tree(rhs), Tree::Template { .. }) => {
                (name, mods, Kind::Class, f::EMPTY)
            }
            Tree::TypeDef { name, mods, rhs } => {
                let param = self.ast.modifiers(mods).flags.is(f::TYPE_PARAM);
                let abstract_ = matches!(self.ast.tree(rhs), Tree::TypeBoundsTree { .. })
                    || self.ast.modifiers(mods).flags.is(f::OPAQUE);
                let kind = if param { Kind::TypeParam } else { Kind::Type };
                (name, mods, kind, if abstract_ && !param { f::DEFERRED } else { f::EMPTY })
            }
            _ => return None,
        };
        let written: FlagSet = self.ast.modifiers(mods).flags.or(extra);
        let text = self.text(name.name).to_owned();
        let encoded = [name_kinds::DEFAULT_GETTER_INIT, name_kinds::DEFAULT_GETTER].concat();
        let text = match text.strip_prefix(&encoded) {
            Some(n) => [nme::CONSTRUCTOR, name_kinds::DEFAULT_GETTER, n].concat(),
            None => text,
        };
        let text = self.check_definition(tree, text, kind, ctx, written);
        let ctor = text == nme::CONSTRUCTOR;
        let within = self.ast.modifiers(mods).private_within.map(|q| self.text(q).to_owned());
        let within = within.map(|q| self.enclosing_class_named(ctx.owner, &q));
        if within == Some(None) {
            self.unsupported(tree, "qualifier of private or protected not an enclosing class");
        }
        let mut flags = if kind.is_term() { written.to_term_flags() } else { written.to_type_flags() };
        if extra == f::DEFERRED_GIVEN_FLAGS {
            flags = flags.and_not(f::FINAL);
        }
        if flags.is(f::PRIVATE) && !ctor && !flags.is(f::PARAM) && !flags.is(f::PARAM_ACCESSOR) {
            flags = flags.or(f::LOCAL);
        }
        if ctor && self.scala2 && self.u.is_primitive_value_class(ctx.owner) {
            flags = flags.and_not(f::PRIVATE);
        }
        if kind == Kind::Val && flags.is(f::ENUM) && self.u.is_static_owner(ctx.owner) {
            flags = flags.or(f::JAVA_STATIC);
        }
        let package_private = flags.is(f::PRIVATE) && self.is_package_level(ctx.owner);
        if package_private {
            flags = flags.and_not(f::PRIVATE_LOCAL);
        }
        self.check_def_name(tree, &text, flags, ctx.owner);
        self.check_reserved_name(tree, &text, kind, flags, ctx.owner);
        let in_package = self.u.symbol(ctx.owner).kind == Kind::Package;
        if in_package {
            self.unenter_classpath_members(ctx.owner, &text, kind, flags);
        }
        let sym = self.syms.define(self.u, self.names, &text, kind, ctx.owner, flags);
        if in_package && self.replaced.is_waiting() {
            self.replace_well_known(sym);
        }
        if self.is_scala2_macro_in_scala3(ctx.owner, written) {
            self.u.unenter(sym);
        }
        if kind == Kind::Class && self.scala2 {
            self.u.set_scala2(sym);
        }
        self.defined_unique(name.name, sym, self.ast.span(tree));
        if flags.is(f::OPAQUE)
            && kind == Kind::Type
            && let Some(&owner_flags) = self.syms.flags.get(&ctx.owner)
        {
            self.syms.set_flags(self.u, ctx.owner, owner_flags.or(f::OPAQUE));
        }
        self.record_access_qualifier(sym, package_private, within.flatten());
        let completion_ctx = match self.levels.outer(ctx.level) {
            Some(outer) if ctor => Ctx { level: outer, ..ctx },
            _ => ctx,
        };
        self.syms.completions.insert(sym, Completion::Pending { tree, ctx: completion_ctx });
        if in_package && tasty::is_package_object_name(&text) {
            self.syms.package_object_defs.entry(ctx.owner).or_default().push(sym);
        }
        if self.syms.by_tree.insert(tree, sym).is_some() {
            self.unsupported(tree, "definition tree shared by two definitions");
        }
        self.syms.def_trees.insert(sym, tree);
        self.record_definition_point(sym, tree);
        if kind == Kind::Class {
            let file = self.file_of(self.ast.span(tree));
            self.syms.class_trees.entry(file).or_default().push((sym, tree));
        }
        if !kind.is_term() {
            self.record_witness_names(sym, mods);
        }
        Some(sym)
    }
}
