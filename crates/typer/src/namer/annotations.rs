// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Annotations of definitions: their classes resolved when the definitions are completed
//! (dotty's `Namer.addAnnotations`), those refused, and the checks of those the typer acts on.

use crate::ctx::Ctx;
use crate::defn::PUBLIC_IN_BINARY;
use crate::typer::Typer;
use crate::typer::nowarn::NOWARN_ANNOT;
use crate::typer::patterns::MAX_ALIAS_STEPS;
use names::nme;
use syntax::ast::constant::Constant;
use syntax::ast::{NodeId, Tree};
use tasty::{Kind, SymbolId, TypeId};

/// The annotation classes refused: those whose meaning dotty's later phases implement and the
/// lowering does not, but where only TASTy is written. A backend's own annotations are its code
/// generator's to read or refuse.
const REFUSED: [&str; 1] = ["scala.native"];

impl Typer<'_> {
    /// Records the classes of the annotations of definition `tree` on its symbol `sym` in the
    /// universe, and the annotations to type in `ctx`; a `@targetName` names `sym` at run time.
    pub fn add_annotations(&mut self, sym: SymbolId, tree: NodeId, ctx: Ctx) {
        let (Tree::ValDef { mods, .. } | Tree::DefDef { mods, .. } | Tree::TypeDef { mods, .. }) =
            *self.ast.tree(tree)
        else {
            return;
        };
        let annots = self.ast.items(self.ast.modifiers(mods).annotations).to_vec();
        if annots.is_empty() {
            return;
        }
        let ctx = self.annot_ctx(sym, ctx);
        for annot in annots {
            let annotation = self.annotation_type(annot, ctx);
            if annotation.as_ref().is_some_and(|&(t, _)| *self.u.ty(t) == tasty::Type::Error) {
                continue;
            }
            let Some((class, metas)) = annotation.and_then(|(t, m)| Some((self.u.class_symbol(t)?, m)))
            else {
                self.unsupported(annot, "annotation");
                continue;
            };
            let name = self.u.full_name(class);
            if REFUSED.contains(&name.as_str()) && !(self.u.is_tasty_only() && self.may_be_native(sym)) {
                self.unsupported_text(annot, format!("annotation @{name}"));
                continue;
            }
            self.check_java_annotation_args(annot, class);
            match name.as_str() {
                "scala.annotation.targetName" => self.enter_target_name(sym, tree, annot),
                tasty::defn::UNROLL => self.check_unroll(sym, tree, annot),
                PUBLIC_IN_BINARY => self.check_public_in_binary(sym, tree),
                NOWARN_ANNOT => self.register_nowarn(annot, tree),
                _ => {}
            }
            metas.into_iter().for_each(|m| self.u.annotate_meta(sym, class, m));
            self.u.annotate(sym, class);
            if self.defn.main_annot(self.u) == Ok(class) {
                self.check_main_owner(sym, annot);
                self.syms.main_annotations.insert(sym, self.ast.span(annot));
            }
            if !self.syms.annotation_trees.iter().any(|&(s, a, _)| (s, a) == (sym, annot)) {
                self.syms.annotation_trees.push((sym, annot, ctx));
                if self.has_args(annot) {
                    let args = self.string_args(annot, class);
                    self.u.annotate_args(sym, class, args);
                }
            }
        }
    }

    /// Whether `sym` is a method without a body of a class other than a trait, as dotty's
    /// `checkWellFormed` asks of a `@native` one.
    fn may_be_native(&self, sym: SymbolId) -> bool {
        let owner = self.u.symbol(sym).owner;
        self.u.is_deferred(sym) && owner.is_some_and(|o| self.u.is_class(o) && !self.u.is_trait(o))
    }

    /// The class of annotation `annot`, its type tree typed in `ctx` (dotty's
    /// `typedAheadAnnotationClass`).
    pub fn annotation_class(&mut self, annot: NodeId, ctx: Ctx) -> Option<(SymbolId, Vec<SymbolId>)> {
        let (tpe, metas) = self.annotation_type(annot, ctx)?;
        Some((self.u.class_symbol(tpe)?, metas))
    }

    /// The dealiased type of annotation `annot` and the classes of the meta-annotations on its way,
    /// its type tree typed in `ctx`.
    fn annotation_type(&mut self, annot: NodeId, ctx: Ctx) -> Option<(TypeId, Vec<SymbolId>)> {
        let mut t = annot;
        while let Tree::Apply { fun: inner, .. }
        | Tree::TypeApply { fun: inner, .. }
        | Tree::Select { qualifier: inner, .. } = *self.ast.tree(t)
        {
            t = inner;
        }
        let Tree::New { tpt } = *self.ast.tree(t) else { return None };
        let typed = self.typed_type(tpt, ctx);
        let mut tpe = self.tpd.tpe(typed);
        let mut metas = Vec::new();
        for _ in 0..MAX_ALIAS_STEPS {
            while let Some((inner, meta)) = self.u.annotated(tpe) {
                metas.extend(self.u.class_symbol(meta));
                tpe = inner;
            }
            match self.alias_step(tpe) {
                next if next == tpe => break,
                next => tpe = next,
            }
        }
        Some((self.dealiased(tpe), metas))
    }

    /// Follows the alias `t` refers to, also that of a script symbol, once, keeping the
    /// annotations of its right-hand side; `t` if it is no alias.
    fn alias_step(&mut self, t: TypeId) -> TypeId {
        let next = self.u.dealias_step(t);
        if next != t {
            return next;
        }
        let Some(s) = self.u.sym_of(t).filter(|&s| self.u.symbol(s).kind == Kind::Type) else { return t };
        self.complete(s);
        let info = self.u.info(s);
        self.u.type_alias(info).unwrap_or(t)
    }

    /// Whether annotation `annot` is applied to arguments.
    fn has_args(&self, annot: NodeId) -> bool {
        let mut t = annot;
        while let Tree::Apply { fun, args } = *self.ast.tree(t) {
            if !self.ast.items(args).is_empty() {
                return true;
            }
            t = fun;
        }
        false
    }

    /// Collects the arguments of annotation `annot` of class `class` by the positions of their
    /// parameters: each one's string if it is a string literal. A named argument is placed by the
    /// constructor of a class of TASTy with a parameter of each name given, one with as many
    /// parameters as arguments first; an only argument stays first, another one unplaced is left out.
    fn string_args(&mut self, annot: NodeId, class: SymbolId) -> Vec<Option<String>> {
        let Tree::Apply { args, .. } = *self.ast.tree(annot) else { return Vec::new() };
        let args = self.ast.items(args).to_vec();
        let name_of = |t: &Self, arg| match *t.ast.tree(arg) {
            Tree::NamedArg { name, .. } => Some(t.text(name.name).to_owned()),
            _ => None,
        };
        let named: Vec<String> = args.iter().filter_map(|&arg| name_of(self, arg)).collect();
        let params =
            if named.is_empty() { Vec::new() } else { self.constructor_params(class, &named, args.len()) };

        let mut out = vec![None; args.len().max(params.len())];
        for (i, &arg) in args.iter().enumerate() {
            let at = match name_of(self, arg) {
                Some(name) => params.iter().position(|p| *p == name).or((args.len() == 1).then_some(0)),
                None => Some(i),
            };
            if let Some(at) = at {
                out[at] = self.string_value(arg);
            }
        }
        out
    }

    /// Determines the parameter names of the constructor of `class`, a class of TASTy, with a
    /// parameter of each name in `named`: the first with `count` parameters, else the first; none
    /// for a class of this run.
    fn constructor_params(&mut self, class: SymbolId, named: &[String], count: usize) -> Vec<String> {
        if self.u.symbol(class).tree.is_none() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for c in self.u.decls_named(class, nme::CONSTRUCTOR) {
            let info = self.u.info(c);
            let tasty::Type::Method { params, .. } = *self.u.ty(info) else { continue };
            let names: Vec<String> =
                self.u.params_of(params).iter().map(|&(n, _)| self.u.name(n).to_owned()).collect();
            let fits = named.iter().all(|n| names.contains(n)) && found.len() != count;
            if fits && (found.is_empty() || names.len() == count) {
                found = names;
            }
        }
        found
    }

    /// The string of literal argument `arg`, named or not.
    pub fn string_value(&self, mut arg: NodeId) -> Option<String> {
        if let Tree::NamedArg { arg: named, .. } = *self.ast.tree(arg) {
            arg = named;
        }
        match self.ast.tree(arg) {
            Tree::Literal { value: Constant::String(s) } => String::from_utf16(s).ok(),
            _ => None,
        }
    }
}
