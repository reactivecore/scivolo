// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/staging/HealType.scala
//   compiler/src/dotty/tools/dotc/staging/CrossStageSafety.scala
//! The tags of the quotes of a file read from TASTy, which dotty's `Staging` finds after the
//! pickler and our typer while typing a source (`record_quote_tags`).

use crate::defn::ref_type;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use rustc_hash::FxHashSet;
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// Records the tags of the quotes at level 0 of unit `root` read from TASTy (`Tpd::quote_tags`):
/// for each abstract type of level 0 a quote's body refers to outside its splices, the `Type`
/// parameter of an enclosing method or the given of an enclosing quote pattern standing for it.
/// A type without one gets no tag, which the lowering refuses.
pub fn quote_tags(u: &mut Universe, tpd: &mut Tpd, root: TNodeId) {
    let Some(quotes) = Quotes::of(u) else { return };
    let mut healer = Healer { u, tpd, quotes, evidence: Vec::new(), level: 0 };
    healer.walk(root);
}

/// The methods a quote, splice and type quote call.
struct Quotes {
    quote: SymbolId,
    splice: SymbolId,
    type_of: SymbolId,
    type_class: SymbolId,
}

impl Quotes {
    fn of(u: &mut Universe) -> Option<Quotes> {
        let runtime = module_class(u, "scala.quoted.runtime", "Expr")?;
        let quoted = module_class(u, "scala.quoted", "Type")?;
        let type_ref = u.class_ref(tasty::defn::QUOTED_TYPE);
        let type_class = u.class_symbol(type_ref)?;
        Some(Quotes {
            quote: *u.decls_named(runtime, "quote").first()?,
            splice: *u.decls_named(runtime, "splice").first()?,
            type_of: *u.decls_named(quoted, "of").first()?,
            type_class,
        })
    }
}

/// The symbol `t` refers to without a prefix or through its owner's `this`.
fn this_or_local(u: &Universe, t: TypeId) -> Option<SymbolId> {
    match u.sym_ref(t) {
        Some((None, s)) => Some(s),
        Some((Some(p), s)) if u.this_of(p).is_some() => Some(s),
        _ => None,
    }
}

/// The class of object `name` of package `pkg`.
fn module_class(u: &mut Universe, pkg: &str, name: &str) -> Option<SymbolId> {
    let pkg = u.package(pkg)?;
    let module = u.decls_named(pkg, name).into_iter().find(|&s| u.symbol(s).kind == Kind::Val)?;
    u.module_class(module)
}

struct Healer<'a> {
    u: &'a mut Universe,
    tpd: &'a mut Tpd,
    quotes: Quotes,
    /// The `Type` of each type in scope that has one, innermost last.
    evidence: Vec<(SymbolId, TypeId)>,
    /// The quote level: quotes add one, splices take one.
    level: i32,
}

impl Healer<'_> {
    fn walk(&mut self, t: TNodeId) {
        let scope = self.evidence.len();
        let outer = self.level;
        match *self.tpd.tree(t) {
            T::DefDef { .. } => {
                for c in self.tpd.children(t) {
                    self.parameter_evidence(c);
                }
            }
            T::CaseDef { pat, .. } => self.pattern_evidence(pat),
            _ => {}
        }
        if self.level == 0 {
            self.tag_applied(t);
        }
        match self.called(t) {
            Some(s) if s == self.quotes.quote || s == self.quotes.type_of => {
                if self.level == 0 {
                    self.tag(t, s == self.quotes.type_of);
                }
                self.level += 1;
            }
            Some(s) if s == self.quotes.splice => self.level -= 1,
            _ => {}
        }
        if let T::QuotePattern { body, .. } = *self.tpd.tree(t)
            && self.level == 0
        {
            self.record(t, body);
        }
        for c in self.tpd.children(t) {
            self.walk(c);
        }
        self.level = outer;
        self.evidence.truncate(scope);
    }

    /// The method `t` calls with one type argument, `m[T](arg)` or `m[T]`.
    fn called(&self, t: TNodeId) -> Option<SymbolId> {
        let fun = match *self.tpd.tree(t) {
            T::Apply { fun, .. } => fun,
            _ => return None,
        };
        let T::TypeApply { fun, .. } = *self.tpd.tree(fun) else { return None };
        self.tpd.sym(fun)
    }

    /// Records the tags of quote `t` applied to its `Quotes` (`'{ e }.apply(quotes)`) on that
    /// application, as the lowering pickles it.
    fn tag_applied(&mut self, t: TNodeId) {
        let T::Apply { fun, .. } = *self.tpd.tree(t) else { return };
        let T::Select { qualifier, .. } = *self.tpd.tree(fun) else { return };
        if self.called(qualifier) != Some(self.quotes.quote) {
            return;
        }
        let T::Apply { args, .. } = *self.tpd.tree(qualifier) else { return };
        if let Some(&body) = self.tpd.items(args).first() {
            self.record(t, body);
        }
    }

    /// Records the tags of quote `t`: of `Type.of[T](quotes)` on its type application.
    fn tag(&mut self, t: TNodeId, is_type: bool) {
        let T::Apply { fun, args } = *self.tpd.tree(t) else { return };
        let T::TypeApply { args: targs, .. } = *self.tpd.tree(fun) else { return };
        let (quote, body) = match is_type {
            true => (fun, self.tpd.items(targs).first().copied()),
            false => (t, self.tpd.items(args).first().copied()),
        };
        if let Some(body) = body {
            self.record(quote, body);
        }
    }

    /// Records the tags of `quote` of body `body`.
    fn record(&mut self, quote: TNodeId, body: TNodeId) {
        let (mut todo, mut defined, mut used) = (vec![body], FxHashSet::default(), Vec::new());
        while let Some(t) = todo.pop() {
            let node = self.tpd.get(t);
            if matches!(node.tree, T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } | T::Bind { .. }) {
                defined.extend(node.sym);
            }
            if let Some(tpe) = node.tpe {
                self.u.map_type(tpe, &mut |u, x| {
                    if let Some(s) = this_or_local(u, x)
                        && !used.contains(&s)
                    {
                        used.push(s);
                    }
                    None
                });
            }
            if self.called(t) != Some(self.quotes.splice) {
                todo.extend(self.tpd.children(t).iter().rev());
            }
        }
        let used: Vec<SymbolId> = used
            .into_iter()
            .filter(|&s| self.is_level_zero_type(s) && !self.defined_within(s, &defined))
            .collect();
        let found = |s| self.evidence.iter().rev().find(|&&(t, _)| t == s).copied();
        let tags: Vec<(SymbolId, TypeId)> = used.into_iter().filter_map(found).collect();
        if !tags.is_empty() {
            self.tpd.set_quote_tags(quote, tags);
        }
    }

    /// Whether `s` or an owner of it is among `defined`.
    fn defined_within(&self, s: SymbolId, defined: &FxHashSet<SymbolId>) -> bool {
        std::iter::successors(Some(s), |&o| self.u.symbol(o).owner).any(|o| defined.contains(&o))
    }

    fn is_level_zero_type(&mut self, s: SymbolId) -> bool {
        matches!(self.u.symbol(s).kind, Kind::Type | Kind::TypeParam)
            && !self.u.is_static_symbol(s)
            && self.u.alias_of(s).is_none()
    }

    /// Adds parameter `p`, if it is a `Type[T]` of a type `T` of level 0, as the evidence of `T`.
    fn parameter_evidence(&mut self, p: TNodeId) {
        let (T::ValDef { .. }, Some(s)) = (self.tpd.tree(p), self.tpd.sym(p)) else { return };
        let info = self.u.info(s);
        let Type::Applied(tycon, args) = *self.u.ty(info) else { return };
        if self.u.class_symbol(tycon) != Some(self.quotes.type_class) {
            return;
        }
        let Some(&arg) = self.u.types_of(args).first() else { return };
        if let Some(t) = this_or_local(self.u, arg) {
            let path = ref_type(self.u, None, s);
            self.evidence.push((t, path));
        }
    }

    /// Adds the givens of the type variables of the quote patterns in `pat` as their evidence.
    fn pattern_evidence(&mut self, pat: TNodeId) {
        let mut todo = vec![pat];
        while let Some(t) = todo.pop() {
            if let T::QuotePattern { bindings, .. } = *self.tpd.tree(t) {
                for b in self.tpd.items(bindings).to_vec() {
                    let Some(v) = self.tpd.sym(b) else { continue };
                    if let Some(given) = self.tpd.pattern_given(v) {
                        let path = self.u.intern_type(Type::Sym(None, given));
                        self.evidence.push((v, path));
                    }
                }
            }
            todo.extend(self.tpd.children(t));
        }
    }
}
