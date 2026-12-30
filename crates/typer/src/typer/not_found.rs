// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Identifiers nothing in scope defines (dotty's `MissingIdent`, E006).

use super::did_you_mean::JDK_ROOTS;
use super::imported_proxies::CONSTRUCTOR_PROXY;
use super::{RefusalKind, Typer};
use crate::ctx::{Ctx, Level, Mode};
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::children::Child;
use syntax::ast::{Ast, NodeId, TName};
use syntax::config::Features;
use tasty::{SymbolId, Type};

/// Why an identifier dotty may still find is refused, followed by its name.
const UNRESOLVED_NAME: &str = "unresolved name";

impl Typer<'_> {
    /// Reports `MissingIdent` for identifier `id` named `name` that `find_ref` finds nowhere in
    /// `ctx`, with dotty's wrong-kind note or "did you mean" hint where it is known: `Not found:
    /// x`.
    pub fn not_found(&mut self, id: NodeId, name: TName, ctx: Ctx) -> TNodeId {
        self.missing(id, name, false, ctx)
    }

    /// `not_found` for identifier `id` named `name`, the function of an application to
    /// arguments if `applied`, else to type arguments, that names neither a term nor a type in
    /// `ctx` (dotty's `typedFunPart` reports the error of the identifier when no constructor
    /// proxy is found); the hint also names classes if `applied`.
    pub fn not_found_called(&mut self, id: NodeId, name: TName, applied: bool, ctx: Ctx) -> TNodeId {
        self.missing(id, name, applied, ctx)
    }

    /// The tree of identifier `id` named `name`, a function whose type names no class with
    /// constructor proxies: the error of `typeChecks` code, else refused.
    pub fn no_proxy(&mut self, id: NodeId, name: TName, ctx: Ctx) -> TNodeId {
        let unbound = self.unbound_in_checked_code(id, name, ctx);
        unbound.unwrap_or_else(|| self.unsupported(id, CONSTRUCTOR_PROXY))
    }

    /// `MissingIdent` for `id` named `name`, the function of an application to arguments if
    /// `applied`; refused in a pattern or an extractor, which an alias may still type or dotty
    /// reports otherwise, in a constructor, from whose arguments dotty reports a member of the
    /// class as inaccessible, under capture checking, whose capture sets name types, and where
    /// dotty may still find the name.
    fn missing(&mut self, id: NodeId, name: TName, applied: bool, ctx: Ctx) -> TNodeId {
        let text = self.text(name.name).to_owned();
        if ctx.mode.is(Mode::PATTERN)
            || ctx.mode.is(Mode::EXTRACTOR)
            || self.u.symbol(ctx.owner).name == nme::CONSTRUCTOR
            || self.feature_enabled(Features::CAPTURE_CHECKING, "experimental.captureChecking", ctx)
            || self.after_refusal()
        {
            return self.unsupported_text(id, format!("{UNRESOLVED_NAME} {text}"));
        }
        let message = match self.missing_ident(&text, name.is_type, applied, ctx) {
            Some(message) => message,
            None if self.may_be_bound(&text, name.is_type, ctx) => {
                return self.unsupported_text(id, format!("{UNRESOLVED_NAME} {text}"));
            }
            None => super::errors::not_found(&text, name.is_type, ""),
        };
        self.error(id, message)
    }

    /// Tells whether a refusal other than of an error dotty reports too is recorded: a name or
    /// member missing after it may be missing because of it, as the binder of a refused pattern.
    pub fn after_refusal(&self) -> bool {
        let kind = self.unsupported.as_ref().map(|r| r.kind);
        kind.is_some_and(|k| !matches!(k, RefusalKind::Error | RefusalKind::DottyError))
    }

    /// Tells whether a root package of the JDK, for a term, a binding of the levels of `ctx` that
    /// `find_ref` does not take, or a member of the self type of a class around has name `text`, or
    /// those are not all known; not a member an import hides, as `x` of `import O.x as y`.
    pub fn may_be_bound(&mut self, text: &str, is_type: bool, ctx: Ctx) -> bool {
        if !is_type && JDK_ROOTS.contains(&text) {
            return true;
        }
        let Some(b) = self.bindings(ctx) else { return true };
        let mut names = b.found.iter().map(|(n, ..)| n).chain(&b.left_out).chain(&b.unknown);
        if names.any(|n| is_named(n, text)) {
            return true;
        }

        let around: Vec<_> = std::iter::successors(Some(ctx.level), |&l| self.levels.outer(l))
            .filter_map(|l| match *self.levels.get(l) {
                Level::Members(c) => Some(c),
                _ => None,
            })
            .collect();
        around.into_iter().any(|c| self.self_type_may_have(c, text))
    }

    /// Whether the given self type of class `c` has a member named `text` not private to another
    /// class, or its members are not all known.
    fn self_type_may_have(&mut self, c: SymbolId, text: &str) -> bool {
        let Some(self_type) = self.u.given_self_type(c) else { return false };
        let refined = self.u.any_part(
            self_type,
            &mut |u, part| matches!(*u.ty(part), Type::Refined(_, name, _) if is_named(u.name(name), text)),
        );
        let bases = self.u.self_type_bases(c);
        refined
            || bases.is_empty()
            || bases.into_iter().any(|base| {
                let Some(own) = self.known_own_bases(base) else { return true };
                own.into_iter().any(|o| {
                    let decls = self.u.decls(o).unwrap_or_default();
                    let mut visible = decls.into_iter().filter(|&d| !self.private_to_other(d, c));
                    visible.any(|d| is_named(&self.u.symbol(d).name, text))
                })
            })
    }
}

/// Whether binding `name`, an object's class named without its `$`, has name `text`.
fn is_named(name: &str, text: &str) -> bool {
    name == text || name.trim_end_matches('$') == text
}

/// Whether `to` is `from` or under it; the trees from `from` to `to` pushed onto `path` if so.
pub fn path_to(ast: &Ast, from: NodeId, to: NodeId, path: &mut Vec<NodeId>) -> bool {
    path.push(from);
    if from == to {
        return true;
    }
    let found = ast.children(from).iter().any(|&c| match c {
        Child::Node(n) => path_to(ast, n, to, path),
        Child::List(l) => ast.items(l).iter().any(|&n| path_to(ast, n, to, path)),
        Child::Clauses(cs) => {
            ast.clause_items(cs).iter().any(|&l| ast.items(l).iter().any(|&n| path_to(ast, n, to, path)))
        }
        Child::Empty | Child::Mods(_) => false,
    });
    if !found {
        path.pop();
    }
    found
}
