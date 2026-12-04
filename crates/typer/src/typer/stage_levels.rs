// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/staging/CrossStageSafety.scala
//   compiler/src/dotty/tools/dotc/staging/StagingLevel.scala
//! The staging levels of the terms and `this` references in quotes and splices (dotty's
//! `checkLevelConsistency`).

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::tags::INLINE;
use tasty::{Kind, SymbolId, Type, TypeId};

/// A term reference or `this` in a quote or splice and the staging level it is at.
struct Access {
    tree: TNodeId,
    level: i32,
}

/// A symbol accessed from a staging level other than its own, and whether through `this`.
#[derive(Clone, Copy)]
struct Wrong {
    sym: SymbolId,
    this: bool,
}

impl Typer<'_> {
    /// Reports each reference in unit `root` to a local term or to `this` of a class from a
    /// staging level other than the one it is defined at: `'{ x }` for a parameter `x` of the
    /// enclosing method, `'{ local }` for a member of the enclosing class (dotty's
    /// `CrossStageSafety.checkLevelConsistency`). The bodies of inline methods are not checked,
    /// as in dotty; nor the quotes that inline calls expand to, imports and the paths in types,
    /// which dotty heals with type tags (`HealType`).
    pub fn check_stage_levels(&mut self, root: TNodeId) {
        let mut levels = FxHashMap::default();
        let mut accesses = Vec::new();
        let mut todo = vec![(root, 0, false)];
        while let Some((t, level, staged)) = todo.pop() {
            let sym = self.tpd.sym(t);
            match *self.tpd.tree(t) {
                T::DefDef { .. } if sym.is_some_and(|s| self.u.symbol(s).flags.has(INLINE)) => continue,
                T::Import { .. } => continue,
                _ if self.tpd.is_type_tree(t) => continue,
                T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } | T::Bind { .. } if level != 0 => {
                    levels.extend(sym.map(|s| (s, level)));
                }
                T::Ident { .. } | T::This { .. } if staged && self.tpd.get(t).tpe.is_some() => {
                    accesses.push(Access { tree: t, level });
                }
                _ => {}
            }
            if let Some(body) = self.quoted_body(t) {
                todo.push((body, level + 1, true));
                let T::Apply { args, .. } = *self.tpd.tree(t) else { continue };
                todo.extend(self.tpd.items(args).iter().map(|&a| (a, level, staged)));
            } else {
                let inner = if self.is_splice(t) { (level - 1, true) } else { (level, staged) };
                todo.extend(self.tpd.children(t).into_iter().map(|c| (c, inner.0, inner.1)));
            }
        }
        accesses.sort_by_key(|a| self.tpd.span(a.tree).start());
        for access in accesses {
            let level_of = |s: SymbolId| levels.get(&s).copied().unwrap_or(0);
            let tpe = self.tpd.tpe(access.tree);
            if let Some(wrong) = self.wrong_level(tpe, access.level, &level_of) {
                let span = self.tpd.span(access.tree);
                let span = if wrong.this && matches!(self.tpd.tree(access.tree), T::Ident { .. }) {
                    span.start_pos()
                } else {
                    span
                };
                self.level_error(wrong, (level_of(wrong.sym), access.level), span);
            }
        }
    }

    /// The body of `t` if it is a quote `quote(body).apply(quotes)`.
    fn quoted_body(&self, t: TNodeId) -> Option<TNodeId> {
        let body = self.quote_body(t)?;
        let T::Apply { fun, .. } = *self.tpd.tree(t) else { return None };
        let T::Select { qualifier, .. } = *self.tpd.tree(fun) else { return None };
        let T::Apply { fun: quote, .. } = *self.tpd.tree(qualifier) else { return None };
        let m = self.tpd.meth_part(quote);
        let s = self.tpd.sym(m)?;
        (self.is_staging_method(s) && self.u.symbol(s).name == "quote").then_some(body)
    }

    /// The local term or class whose `this` type `tpe` at staging `level` refers to from another
    /// level, also through its prefixes.
    fn wrong_level(&mut self, tpe: TypeId, level: i32, level_of: &dyn Fn(SymbolId) -> i32) -> Option<Wrong> {
        match *self.u.ty(tpe) {
            Type::Sym(prefix, s) if self.is_local_term(s) && prefix.is_none_or(|p| self.is_no_prefix(p)) => {
                (level_of(s) != level).then_some(Wrong { sym: s, this: false })
            }
            Type::Sym(Some(prefix), s) if self.u.symbol(s).kind != Kind::Package => {
                self.wrong_level(prefix, level, level_of)
            }
            Type::TermRef(prefix, _) => self.wrong_level(prefix, level, level_of),
            Type::Annotated(parent, _) => self.wrong_level(parent, level, level_of),
            Type::This(tref) => {
                let cls = self.u.class_symbol(tref)?;
                let wrong = !self.u.is_static_owner(cls) && level != -1 && level_of(cls) != level;
                wrong.then_some(Wrong { sym: cls, this: true })
            }
            _ => None,
        }
    }

    /// Whether `s` is a term owned by a term, not by a class or package.
    fn is_local_term(&self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        sym.kind.is_term()
            && sym.owner.is_some_and(|o| !matches!(self.u.symbol(o).kind, Kind::Class | Kind::Package))
    }

    fn is_no_prefix(&self, t: TypeId) -> bool {
        matches!(*self.u.ty(t), Type::NoPrefix)
    }

    /// Reports `wrong`, defined at level `levels.0` and accessed at level `levels.1`, at `span`
    /// (dotty's `levelError`).
    fn level_error(&mut self, wrong: Wrong, levels: (i32, i32), span: Span) {
        let (defined, level) = levels;
        let s = wrong.sym;
        let shown = match wrong.this {
            true if self.u.is_module_class(s) => self.syms.described(self.u, s),
            true => format!("{}.this", self.u.symbol(s).name),
            false => self.syms.described(self.u, s),
        };
        let hint = if self.u.symbol(s).flags.has(INLINE) && defined < level {
            "\n\nHint: Staged references to inline definition in quotes are only inlined after the quote is spliced into level 0 code by a macro. Try moving this inline definition in a statically accessible location such as an object (this definition can be private)."
                .to_owned()
        } else if level > 0 && self.is_quotes(s) {
            format!(
                "\n\nHint: Nested quote needs a local context defined at level {level}.\nOne way to introduce this context is to give the outer quote the type `Expr[Quotes ?=> Expr[T]]`."
            )
        } else {
            String::new()
        };
        let msg = format!(
            "access to {shown} from wrong staging level:\n - the definition is at level {defined},\n - but the access is at level {level}.{hint}"
        );
        self.error_at(span, msg);
    }

    /// Whether the type of term `s` derives from `scala.quoted.Quotes`.
    fn is_quotes(&mut self, s: SymbolId) -> bool {
        let Some(quotes) = self.resolve_full_name("scala.quoted.Quotes", true) else { return false };
        let info = self.u.info(s);
        self.u.class_symbol(info).is_some_and(|c| self.u.derives_from(c, quotes))
    }
}
