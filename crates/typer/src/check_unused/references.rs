// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! The references a typed tree is, resolved to the imports around them (dotty's
//! `CheckUnused.transformIdent`, `transformSelect`, `transformTypeTree`).

use super::CheckUnused;
use super::prefixes::{class_of, is_effective_root, prefix_of, type_symbol};
use crate::Typer;
use crate::sealed::is_accessible_child;
use crate::tpd::TNodeId;
use tasty::tags::SEALED;
use tasty::{SymbolId, Type, TypeId};

/// How many prefixes of a synthetic reference are resolved (dotty's `loopOverPrefixes`).
const MAX_PREFIXES: usize = 10;

impl CheckUnused {
    /// Resolves identifier `t` written `name` (dotty's `transformIdent`); a synthetic one without
    /// extent, an implicit argument or conversion, also through its prefixes.
    pub fn ident(&mut self, typer: &mut Typer, t: TNodeId, name: &str) {
        let node = typer.tpd.get(t);
        let (span, sym) = (node.span, node.sym);
        let Some(tpe) = node.tpe else { return };
        let synthetic_point = span.exists() && span.is_synthetic() && span.start() == span.end();
        let Some(sym) = sym else {
            if let Some(class) = typer.u.class_symbol(tpe) {
                let prefix = self.import_prefix(typer, tpe);
                self.resolve_usage(typer, class, Some(name), prefix, true);
            }
            return;
        };
        let imports = self.is_user_code(span) || synthetic_point;
        if synthetic_point {
            self.prefixes(typer, tpe, imports);
        }
        let prefix = self.import_prefix(typer, tpe);
        match self.targets.contains(&t) {
            true => self.resolve_import(typer, sym, Some(name), prefix, imports),
            false => self.resolve_usage(typer, sym, Some(name), prefix, imports),
        }
    }

    /// Resolves the classes of the prefixes of `tpe`, the type of a synthetic reference, up to the
    /// root (dotty's `loopOverPrefixes`).
    pub fn prefixes(&mut self, typer: &mut Typer, tpe: TypeId, imports: bool) {
        let mut prefix = prefix_of(typer, tpe);
        for _ in 0..MAX_PREFIXES {
            let Some(p) = prefix else { break };
            let Some(class) = class_of(typer, p).filter(|&c| !is_effective_root(typer, c)) else { break };
            self.resolve_usage(typer, class, None, None, imports);
            prefix = prefix_of(typer, p);
        }
    }

    /// Resolves selection `t` of `name` from `qualifier` if the typer made it of an identifier,
    /// the qualifier synthetic and a stable path; a written type selection, `java.util.ArrayList`,
    /// by its type alone, as dotty's type trees; records a use of its symbol, of a selection
    /// without one of its result's class, otherwise (dotty's `transformSelect`).
    pub fn select(&mut self, typer: &mut Typer, t: TNodeId, qualifier: TNodeId, name: &str) {
        let tpe = typer.tpd.get(t).tpe;
        let result = tpe.map(|tpe| typer.final_result(tpe));
        let Some(sym) = typer.tpd.sym(t).or_else(|| result.and_then(|r| type_symbol(typer, r))) else {
            return;
        };
        let target = self.targets.contains(&t);
        let q = typer.tpd.get(qualifier);
        let (q_span, q_tpe) = (q.span, q.tpe);
        let Some(q_tpe) = q_tpe else { return };
        let importable = q_span.exists()
            && q_span.is_synthetic()
            && !matches!(typer.u.ty(q_tpe), Type::This(_) | Type::Super(..))
            && typer.is_stable_path(qualifier);
        let written = typer.tpd.original_name(t).map(|n| typer.text(n.name).to_owned());
        let name = written.as_deref().unwrap_or(name);
        let renamed = typer.u.symbol(sym).name != name;
        if importable || renamed {
            let name = renamed.then_some(name);
            match target {
                true => self.resolve_import(typer, sym, name, Some(q_tpe), true),
                false => self.resolve_usage(typer, sym, name, Some(q_tpe), true),
            }
        } else if typer.u.is_type_symbol(sym) && !typer.tpd.span(t).is_synthetic() {
            self.resolve_usage(typer, sym, Some(name), None, true);
        } else if !target {
            self.ref_usage(typer, sym);
        }
    }

    /// Resolves the annotation of type tree `t`, the type of a written one otherwise (dotty's
    /// `transformTypeTree`).
    pub fn type_tree(&mut self, typer: &mut Typer, t: TNodeId, inferred: bool) {
        let Some(tpe) = typer.tpd.get(t).tpe else { return };
        if let Some(annot) = typer.tpd.tpt_annotation(t) {
            self.walk(typer, annot);
            return;
        }
        if let Type::Annotated(_, annot) = *typer.u.ty(tpe) {
            if let Some(s) = typer.u.class_symbol(annot) {
                let name = typer.u.symbol(s).name.clone();
                self.resolve_usage(typer, s, Some(&name), None, true);
            }
            return;
        }
        if inferred {
            return;
        }
        if let Some(s) = type_symbol(typer, tpe) {
            let written = typer.tpd.original_name(t).map(|n| typer.text(n.name).to_owned());
            let name = written.unwrap_or_else(|| typer.u.symbol(s).name.clone());
            self.resolve_usage(typer, s, Some(&name), None, true);
        }
    }

    /// Resolves the path of the given `Type[T]` of each type of an outer level quote `t` refers
    /// to, and the stable prefixes of that path (the references dotty's `HealType` leaves).
    pub fn quote_tags(&mut self, typer: &mut Typer, t: TNodeId) {
        let paths: Vec<TypeId> = typer.tpd.quote_tags(t).iter().map(|&(_, path)| path).collect();
        let imports = self.is_user_code(typer.tpd.span(t));
        for path in paths {
            let mut next = Some(path);
            for _ in 0..MAX_PREFIXES {
                let Some(p) = next else { break };
                let Some(sym) = typer.u.sym_of(p).filter(|&s| typer.u.symbol(s).is_term()) else { break };
                let name = typer.u.symbol(sym).name.clone();
                let prefix = self.import_prefix(typer, p);
                self.resolve_usage(typer, sym, Some(&name), prefix, imports);
                next = prefix_of(typer, p);
            }
        }
    }

    /// Resolves the type argument of each `@Child[C]` annotation sealed class `s` gets: its
    /// children, the class itself for a child it cannot name (dotty's `traverseAnnotations` of
    /// the annotations `Namer.addChild` adds).
    pub fn sealed_children(&mut self, typer: &mut Typer, s: SymbolId) {
        if !typer.u.is_class(s) || !typer.u.symbol(s).flags.has(SEALED) {
            return;
        }
        let Ok(children) = typer.sealed_children(s) else { return };
        for c in children {
            let child = if is_accessible_child(typer.u, c, s) { c } else { s };
            let module_class = typer.u.is_module(child).then(|| typer.u.module_class(child)).flatten();
            let class = module_class.unwrap_or(child);
            let name = typer.u.symbol(class).name.clone();
            self.resolve_usage(typer, class, Some(&name), None, true);
        }
    }

    /// The prefix a reference of type `tpe` is imported from, a package object's package
    /// (dotty's `importPrefix.skipPackageObject`).
    pub fn import_prefix(&self, typer: &mut Typer, tpe: TypeId) -> Option<TypeId> {
        let prefix = prefix_of(typer, tpe)?;
        match class_of(typer, prefix) {
            Some(c) if typer.u.is_package_object(c) => prefix_of(typer, prefix),
            _ => Some(prefix),
        }
    }
}
