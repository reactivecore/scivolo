// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The implicit searches of `quotes.reflect`, which the typer answers between runs of the
//! expansion (`Implicits.search`), and `CompilationInfo`.

use super::decode::symbol;
use super::{Fallible, Refusal};
use crate::host::Host;
use std::collections::HashSet;
use syntax::source::SourceFile;
use tasty::tags::{GIVEN, IMPLICIT};
use tasty::{FileId, Kind, SymbolId, Type, TypeId};
use typer::inlining::{Annotations, Answer, Question, Search};
use typer::tpd::{TNodeId, Tree as T};

/// What the typer gives an expansion: the unit's annotations, the questions answered so far,
/// whether it expands while typing and the definitions being completed; the question the
/// expansion asks next.
#[derive(Default)]
pub struct FromTyper {
    pub annotations: Annotations,
    pub searched: Vec<(Question, Answer)>,
    pub while_typing: bool,
    pub completing: Vec<SymbolId>,
    /// The definitions this run searched implicit arguments in, in order.
    pub searched_in: Vec<SymbolId>,
    /// The types whose definitions `known_parts` has found typed.
    pub known: HashSet<TypeId>,
    /// The TASTy file whose source `Host::expansion` is in: that of a quote of another macro.
    pub expansion_file: Option<FileId>,
    /// The code of `typeChecks` that a `Host::expansion` in another source is in.
    pub checked_code: Option<SourceFile>,
    /// Whether the call is in code of `typeChecks`, whose errors have spans in another source.
    pub in_checked_code: bool,
    /// The arguments written in `checked_code`.
    pub checked_args: Vec<TNodeId>,
    pub wanted: Option<Question>,
}

/// The refusal that stops a run asking for a search.
pub const SEARCH: Refusal = Refusal::search("an implicit search the typer answers");

impl Host {
    pub fn is_while_typing(&self) -> bool {
        self.typer.while_typing
    }

    pub fn macro_settings(&self) -> String {
        self.settings.macro_settings.join("\n")
    }

    /// Tells whether `-Yretain-trees` is set.
    pub fn retains_trees(&self) -> bool {
        self.settings.retain_trees
    }

    /// Answers a search of an implicit argument of type `pt` as `answered` does; searched by the
    /// `asQuotes` of symbol `owner` or its holes' (`-1` for none). `rest` is `n`, then `n` pairs
    /// of a quote and its hole the searching `Quotes` fill, outermost first (`n` is `-1` for
    /// `Quotes` not known to fill any), then the candidates left out (`Implicits.searchIgnoring`).
    /// The givens and implicits of the owners are in scope, inside them those of each quote at
    /// its hole, by nested scope; the search is in the definition `Symbol.spliceOwner` gives.
    pub fn search(&mut self, pt: TypeId, owner: i32, rest: Vec<i32>) -> Fallible<Vec<i32>> {
        const REFUSED: Refusal =
            Refusal::gap("an implicit search inside a quote or owner that may define candidates");
        let (&n, rest) = rest.split_first().ok_or(super::decode::NO_ARGUMENTS)?;
        let (holes, ignored) =
            rest.split_at_checked(2 * n.max(0) as usize).ok_or(super::decode::NO_ARGUMENTS)?;
        let ignored = ignored.iter().map(|&s| symbol(s)).collect::<Fallible<Vec<_>>>()?;
        let holes = match n {
            0.. => holes.chunks(2).map(|p| self.hole_at(p[0], p[1])).collect::<Fallible<Vec<_>>>()?,
            _ => self.running_holes(),
        };
        let definition = self.owner_in_holes(owner, &holes)?;
        let mut locals = match owner {
            0.. => vec![self.owner_givens(symbol(owner)?)?.ok_or(REFUSED)?],
            _ => Vec::new(),
        };
        for (root, hole) in holes {
            let found = self.quote_givens(root, hole).ok_or(REFUSED)?;
            if n < 0 && !found.is_empty() {
                return Err(REFUSED);
            }
            locals.extend(found);
        }
        let same_named = self.same_named_before(definition);
        self.answered(Search { pt, ignored, locals, owner: Some(definition), same_named })
    }

    /// Counts the definitions with the name and owners of `definition` that this run searched in
    /// before it, noting it.
    fn same_named_before(&mut self, definition: SymbolId) -> usize {
        if !self.typer.searched_in.contains(&definition) {
            self.typer.searched_in.push(definition);
        }
        let (name, path) = (&self.u.symbol(definition).name, self.owner_path(definition));
        let before = self.typer.searched_in.iter().take_while(|&&d| d != definition);
        before.filter(|&&d| self.u.symbol(d).name == *name && self.owner_path(d) == path).count()
    }

    /// The givens and implicits of quote `root` in scope at `hole`, by nested scope, outermost
    /// first (dotty's `TreeMapWithImplicits` in `PickledQuotes`); none if it holds an import or
    /// a class inheriting one.
    fn quote_givens(&mut self, root: TNodeId, hole: TNodeId) -> Option<Vec<Vec<SymbolId>>> {
        let (imports, types) =
            self.tpd.fold((false, Vec::new()), root, &mut |(mut imports, mut types), d| {
                match self.tpd.tree(d) {
                    T::Import { .. } => imports = true,
                    T::TypeDef { .. } => types.extend(self.tpd.sym(d)),
                    _ => {}
                }
                (imports, types)
            });
        if imports || types.into_iter().any(|s| self.inherited_givens(s)) {
            return None;
        }
        Some(typer::inlining::implicit_scopes_at(&self.tpd, &self.u, (root, hole)).unwrap_or_default())
    }

    /// The givens and implicits of `s` and its owners up to the splice owner: the parameters of
    /// implicit and contextual clauses of methods, the members of classes; none if one of them
    /// is a given, a class inheriting one or `s` is outside the splice owner.
    fn owner_givens(&mut self, mut s: SymbolId) -> Fallible<Option<Vec<SymbolId>>> {
        let mut found = Vec::new();
        while s != self.owner {
            let Some(owner) =
                self.u.symbol(s).owner.filter(|_| !self.is_given(s) && !self.inherited_givens(s))
            else {
                return Ok(None);
            };
            if self.u.is_class(s) {
                let decls = self.u.symbol(s).decls.clone();
                found.extend(
                    decls.into_iter().filter(|&m| self.u.symbol(m).kind.is_term() && self.is_given(m)),
                );
            } else if self.u.symbol(s).kind == Kind::Def {
                found.extend(self.given_params(s)?);
            }
            s = owner;
        }
        Ok(Some(found))
    }

    /// The parameters of the implicit and contextual clauses of method `s`.
    fn given_params(&mut self, s: SymbolId) -> Fallible<Vec<SymbolId>> {
        let clauses = self.method_params(s)?;
        let mut t = self.u.info(s);
        let mut found = Vec::new();
        for clause in clauses {
            match *self.u.ty(t) {
                Type::Method { result, implicit, contextual, .. } => {
                    if implicit || contextual {
                        found.extend(clause.into_iter().filter_map(|p| self.tpd.sym(p)));
                    }
                    t = result;
                }
                Type::Poly { result, .. } => t = result,
                _ => break,
            }
        }
        Ok(found)
    }

    /// Whether `s` is a class with a base other than itself that has a given or an implicit
    /// member.
    fn inherited_givens(&mut self, s: SymbolId) -> bool {
        self.u.is_class(s)
            && self
                .u
                .linearization(s)
                .into_iter()
                .any(|b| b != s && self.u.symbol(b).decls.iter().any(|&m| self.is_given(m)))
    }

    fn is_given(&self, s: SymbolId) -> bool {
        let flags = self.u.symbol(s).flags;
        flags.has(GIVEN) || flags.has(IMPLICIT)
    }
}
