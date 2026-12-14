// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Splicer.scala
//! References of a macro's result to definitions that are not in scope there (dotty's
//! `Splicer.checkEscapedVariables`).

use super::Inlining;
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::FxHashSet;
use tasty::tags::{GIVEN, LAZY, MUTABLE, OBJECT};
use tasty::{Kind, SymbolId};

/// The definitions of an expansion and those in scope where the walk is.
struct Scopes {
    /// The first symbol defined by the expansion.
    fresh: SymbolId,
    /// The symbols defined in the macro's arguments.
    of_args: FxHashSet<SymbolId>,
    in_scope: FxHashSet<SymbolId>,
    /// The symbols of `in_scope` in the order they were entered.
    entered: Vec<SymbolId>,
}

impl Scopes {
    fn enter(&mut self, s: SymbolId) {
        if self.in_scope.insert(s) {
            self.entered.push(s);
        }
    }

    /// Leaves the scopes entered since `entered` had length `mark`.
    fn leave(&mut self, mark: usize) {
        for s in self.entered.drain(mark..) {
            self.in_scope.remove(&s);
        }
    }
}

impl Inlining<'_> {
    /// Reports at the outermost inline call each identifier in macro result `tree` of a value,
    /// method or type that the macro's quotes or its arguments `args` define, but not around the
    /// identifier: `x` of `'{ val x = 1; ${ out = 'x; .. } }` in a result `'{ $out }`; whether
    /// there was one. `fresh` is the first symbol defined since the macro ran. A member of a class
    /// in scope is in scope, also before its definition, where dotty reports it (`docs/upstream-bugs.md`).
    pub fn reports_escaped_variables(&mut self, tree: TNodeId, args: &[TNodeId], fresh: SymbolId) -> bool {
        let of_args = args.iter().flat_map(|&a| self.symbols_defined_in(a)).collect();
        let mut scopes = Scopes { fresh, of_args, in_scope: FxHashSet::default(), entered: Vec::new() };
        let mut escaped = Vec::new();
        self.find_escaped(tree, &mut scopes, &mut escaped);
        for &s in &escaped {
            let kind = self.variable_kind(s);
            let name = &self.u.symbol(s).name;
            let msg = format!(
                "While expanding a macro, a reference to {kind} {name} was used outside the scope where it was defined"
            );
            self.error(self.outermost_span, msg);
        }
        !escaped.is_empty()
    }

    /// Adds to `escaped` the symbols that identifiers in `t` refer to out of their scope, where
    /// `scopes` are those around `t`.
    fn find_escaped(&self, t: TNodeId, scopes: &mut Scopes, escaped: &mut Vec<SymbolId>) {
        let mark = scopes.entered.len();
        let scoped = match *self.tpd.tree(t) {
            T::Ident { .. } => {
                escaped.extend(self.tpd.sym(t).filter(|&s| self.is_escaped(s, scopes)));
                return;
            }
            T::Block { stats, .. } => {
                for &s in self.tpd.items(stats) {
                    self.enter_definition(s, scopes);
                }
                true
            }
            T::CaseDef { pat, .. } => {
                self.symbols_defined_in(pat).into_iter().for_each(|s| scopes.enter(s));
                true
            }
            _ => {
                self.enter_definition(t, scopes);
                false
            }
        };

        let call = if let T::Inlined { call, .. } = *self.tpd.tree(t) { call } else { None };
        for c in self.tpd.children(t).into_iter().filter(|&c| Some(c) != call) {
            self.find_escaped(c, scopes, escaped);
        }
        if scoped {
            scopes.leave(mark);
        }
    }

    /// Brings the symbol of `t` in scope if `t` is a definition or pattern variable.
    fn enter_definition(&self, t: TNodeId, scopes: &mut Scopes) {
        if super::macro_definitions::is_definition(self.tpd.tree(t))
            || matches!(self.tpd.tree(t), T::Bind { .. })
        {
            self.tpd.sym(t).into_iter().for_each(|s| scopes.enter(s));
        }
    }

    /// Whether the expansion or an argument of the macro defines `s` in a value or method, and
    /// neither it nor the class it is a member of is in scope.
    fn is_escaped(&self, s: SymbolId, scopes: &Scopes) -> bool {
        let symbol = self.u.symbol(s);
        let owner = |&o: &SymbolId| self.u.symbol(o).owner;
        let local = || std::iter::successors(symbol.owner, owner).any(|o| self.u.symbol(o).kind.is_term());
        (s.0 >= scopes.fresh.0 || scopes.of_args.contains(&s))
            && !scopes.in_scope.contains(&s)
            && !symbol.owner.is_some_and(|o| scopes.in_scope.contains(&o))
            && local()
    }

    /// The kind of definition `s` in dotty's messages.
    fn variable_kind(&self, s: SymbolId) -> &'static str {
        let symbol = self.u.symbol(s);
        match symbol.kind {
            Kind::Class if self.u.is_trait(s) => "trait",
            Kind::Class => "class",
            Kind::Type | Kind::TypeParam => "type",
            Kind::Param => "parameter",
            _ if symbol.flags.has(GIVEN) => "given instance",
            Kind::Def => "method",
            _ if symbol.flags.has(OBJECT) => "object",
            _ if symbol.flags.has(MUTABLE) => "variable",
            _ if symbol.flags.has(LAZY) => "lazy value",
            _ => "value",
        }
    }
}
