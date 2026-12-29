// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/reflect/FromSymbol.scala
//   compiler/src/dotty/tools/dotc/transform/Splicer.scala
//! The macro owner, the definitions in macro arguments (which dotty's `Splicer` copies, without
//! their trees) and the definitions `Symbol.tree` makes from symbols without a tree.

use super::Fallible;
use crate::host::Host;
use names::nme;
use std::collections::HashSet;
use syntax::ast::TName;
use tasty::tags::{CASE, ENUM, MACRO, OBJECT, SYNTHETIC};
use tasty::{Flags, Kind, SymbolId, Type};
use typer::tpd::{Mark, TNodeId, Tree as T};

/// The expressions passed to the macro and the symbols defined in them, collected on first use.
#[derive(Default)]
pub struct Args {
    roots: Vec<TNodeId>,
    defined: Option<HashSet<SymbolId>>,
}

impl Args {
    /// Whether `s` is among the symbols collected as defined in an argument.
    pub fn defines(&self, s: SymbolId) -> bool {
        self.defined.as_ref().is_some_and(|d| d.contains(&s))
    }

    /// Whether `t` is an expression passed to the macro.
    pub fn is_root(&self, t: TNodeId) -> bool {
        self.roots.contains(&t)
    }
}

impl Host {
    /// The value `macro` of type `Any` that owns the splice (dotty's `Splicer.splice`).
    pub fn macro_owner(&mut self) -> SymbolId {
        if let Some(s) = self.made.macro_owner {
            return s;
        }
        let flags = Flags::default().with(MACRO).with(SYNTHETIC);
        let s = super::symbols::local(&mut self.u, "macro", Kind::Val, self.owner, flags);
        let any = self.u.class_ref("scala.Any");
        self.u.set_info(s, any);
        *self.made.macro_owner.insert(s)
    }

    /// Expression `t` numbered as an argument of the macro.
    pub fn add_arg(&mut self, t: TNodeId) -> u32 {
        self.made.args.roots.push(t);
        self.note_inlined(t);
        self.add_tree(t)
    }

    /// Whether `s` is defined in an argument of the macro.
    pub fn in_args(&mut self, s: SymbolId) -> bool {
        if self.made.args.defined.is_none() {
            let (mut defined, mut todo) = (HashSet::new(), self.made.args.roots.clone());
            while let Some(t) = todo.pop() {
                if matches!(
                    self.tpd.tree(t),
                    T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } | T::Bind { .. }
                ) {
                    defined.extend(self.tpd.sym(t));
                }
                todo.extend(self.tpd.children(t));
            }
            self.made.args.defined = Some(defined);
        }
        self.made.args.defines(s)
    }

    /// Finds owner `o` of `s` as dotty's macros see it: the macro owner if `s` is an outermost
    /// definition of an argument of the macro (dotty's `Splicer` changes its owner) or of a quote
    /// or tree the macro made.
    pub fn spliced_owner(&mut self, s: SymbolId, o: SymbolId) -> SymbolId {
        let made = s.0 >= self.first_made.0 && o == self.owner && !self.annotating;
        let outermost = made || self.in_args(s) && !self.in_args(o);
        if outermost && self.made.macro_owner != Some(s) { self.macro_owner() } else { o }
    }

    /// The definition of `s` made from its symbol, without right-hand sides (dotty's
    /// `definitionFromSym` of a symbol without a tree); none for a package. It and those in it are
    /// marked `MadeFromSymbol`, but those of symbols made with them, which have no other.
    pub fn definition_from_symbol(&mut self, s: SymbolId) -> Fallible<Option<TNodeId>> {
        self.known_declarations(s)?;
        let (first_tree, first_symbol) = (self.tpd.len(), self.u.next_symbol());
        let made = self.unmarked_from_symbol(s);
        for t in (first_tree..self.tpd.len()).map(TNodeId::new) {
            let definition = matches!(
                self.tpd.tree(t),
                T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } | T::Bind { .. }
            );
            if definition && self.tpd.sym(t).is_some_and(|s| s.0 < first_symbol.0) {
                self.tpd.mark(t, Mark::MadeFromSymbol);
            }
        }
        made
    }

    fn unmarked_from_symbol(&mut self, s: SymbolId) -> Fallible<Option<TNodeId>> {
        let sym = self.u.symbol(s);
        let (kind, flags) = (sym.kind, sym.flags);
        Ok(Some(match kind {
            Kind::Package => return Ok(None),
            Kind::Class => self.class_from_symbol(s)?,
            Kind::Type if flags.has(CASE) => {
                let (body, span) = (self.wildcard(), self.expansion);
                let name = TName { name: self.names.intern(&self.u.symbol(s).name), is_type: true };
                let tpe = self.reflect().symbol_ref(s);
                self.tpd.node(T::Bind { name, body }, span, Some(tpe), Some(s))
            }
            Kind::Type | Kind::TypeParam => self.type_def_from_symbol(s),
            Kind::Def => self.def_def(s, None)?,
            Kind::Val if flags.has(CASE) && !flags.has(OBJECT) && !flags.has(ENUM) => {
                let pattern = self.wildcard();
                self.bind(s, pattern)?
            }
            _ => {
                let info = self.u.info(s);
                let tpt = self.reflect().type_tree(info);
                let span = self.expansion;
                self.reflect().build()?.val_def(s, tpt, None, span)
            }
        }))
    }

    /// `TypeDef(name, TypeTree(info))` of type `s`, its info as bounds: an alias's both its type.
    fn type_def_from_symbol(&mut self, s: SymbolId) -> TNodeId {
        let info = self.u.info(s);
        let (lo, hi) = match *self.u.ty(info) {
            Type::Bounds(lo, hi) => (lo, hi),
            Type::Alias(t) => (t, t),
            _ => (info, info),
        };
        let (lo, hi) = (self.reflect().type_tree(lo), self.reflect().type_tree(hi));
        let rhs = self.type_bounds_tree(lo, hi);
        let name = TName { name: self.names.intern(&self.u.symbol(s).name), is_type: true };
        let tpe = self.reflect().symbol_ref(s);
        self.tpd.node(T::TypeDef { name, rhs }, self.expansion, Some(tpe), Some(s))
    }

    /// Builds `TypeBoundsTree(lo, hi)`: of type `= lo` if both are the same tree, else
    /// `>: lo <: hi` (dotty's `tpd.TypeBoundsTree`).
    pub fn type_bounds_tree(&mut self, lo: TNodeId, hi: TNodeId) -> TNodeId {
        let (lo_tpe, hi_tpe) = (self.tpd.tpe(lo), self.tpd.tpe(hi));
        let bounds = if lo == hi { Type::Alias(lo_tpe) } else { Type::Bounds(lo_tpe, hi_tpe) };
        let bounds = self.u.intern_type(bounds);
        self.tpd.node(T::TypeBoundsTree { lo, hi, alias: None }, self.expansion, Some(bounds), None)
    }

    /// The definition of class `cls` from its symbol: its constructor, parents and the trees
    /// `Symbol.tree` gives of its declarations.
    fn class_from_symbol(&mut self, cls: SymbolId) -> Fallible<TNodeId> {
        let mut decls = self.u.symbol(cls).decls.clone();
        let ctor = decls.iter().copied().find(|&d| self.u.is_constructor(d));
        let constr = ctor.unwrap_or_else(|| {
            super::symbols::local(&mut self.u, nme::CONSTRUCTOR, Kind::Def, cls, Flags::default())
        });
        let constr = self.definition_from_symbol(constr)?;
        decls.retain(|&d| Some(d) != ctor && !self.u.symbol(d).name.starts_with(nme::LOCAL_DUMMY_PREFIX));
        let mut body = Vec::new();
        for d in decls {
            body.extend(self.symbol_tree(d)?);
        }
        let parents: Vec<TNodeId> =
            self.u.parents(cls).into_iter().map(|p| self.reflect().type_tree(p)).collect();
        let span = self.expansion;
        let (parents, body) = (self.tpd.list(&parents), self.tpd.list(&body));
        let template = T::Template { constr: constr.ok_or("a constructor")?, parents, self_: None, body };
        let rhs = self.tpd.node(template, span, None, None);
        let name = TName { name: self.names.intern(&self.u.symbol(cls).name), is_type: true };
        let tpe = self.reflect().symbol_ref(cls);
        Ok(self.tpd.node(T::TypeDef { name, rhs }, span, Some(tpe), Some(cls)))
    }
}
