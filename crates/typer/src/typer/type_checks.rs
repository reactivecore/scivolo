// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala
//! The code of `scala.compiletime.testing.typeChecks` parsed and typed in the context of the
//! call (dotty's `Inlines.Intrinsics.compileForErrors`).

use super::did_you_mean::close;
use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use crate::inlining::{CheckedErrors, ErrorKind, code_errors};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{Ast, NodeId, TName, Tree};
use syntax::config::Config;
use syntax::desugar::Desugar;
use syntax::diag::Level;
use syntax::parse::Parser;
use syntax::source::SourceFile;
use tasty::tags::{EXTENSION, GIVEN, IMPLICIT, SYNTHETIC};
use tasty::{Flags, Kind, Symbol, SymbolId, Type, TypeId};

/// The refusal of code of `typeChecks` with errors after a refusal an attempt in it undid.
const UNDONE_REFUSAL: &str = "errors of typeChecks code after an undone refusal";

impl Typer<'_> {
    /// Statements `code` as a block typed in `ctx`, owned by a synthetic value of the context's
    /// owner, its spans in another source at the offsets of `code`; the errors if parsing or
    /// typing them reports one, whose diagnostics and the constructs outside the subset it holds
    /// are dropped (dotty's `compileForErrors` up to the typer).
    pub fn typed_code_in(&mut self, code: &str, ctx: Ctx) -> Result<TNodeId, CheckedErrors> {
        let source = SourceFile::new("tasty-reflect", code);
        let mut p = Parser::new(&source, self.names, Config::default());
        p.ast = std::mem::take(&mut *self.ast);
        p.fresh = std::mem::take(&mut *self.fresh);
        let first = p.ast.node(Tree::Empty).index();
        let block = p.parse_block();
        let syntax_errors = code_errors(&p.s.diags.items, ErrorKind::Parser);
        let parsed = !p.s.diags.has_errors();
        let cfg = p.s.cfg;
        let block = parsed.then(|| {
            Desugar::new(&mut p.ast, p.s.names, &mut p.s.diags, &mut p.fresh, &source, cfg).expr(block)
        });
        let desugared = !p.s.diags.has_errors();
        let end = p.ast.node(Tree::Empty).index();
        *self.ast = std::mem::take(&mut p.ast);
        *self.fresh = std::mem::take(&mut p.fresh);
        for i in first..end {
            let node = self.ast.get_mut(NodeId::new(i));
            node.span = node.span.in_other_source();
        }
        if !parsed {
            return Err(syntax_errors);
        }
        let block = block.filter(|_| desugared).ok_or(None)?;
        let dummy = self.u.define(Symbol {
            name: "$typingDummy".to_owned(),
            kind: Kind::Val,
            owner: None,
            flags: Flags(1 << SYNTHETIC),
            target: None,
            is_extern: false,
            derived: false,
            decls: Vec::new(),
            tree: None,
        });
        self.u.set_owner(dummy, ctx.owner);
        self.u.set_info(dummy, tasty::ANY);
        let (mark, erasure_mark) = (self.diags.items.len(), self.erasure_diags.items.len());
        let (expansion_mark, self_mark) = (self.expansion_errors.len(), self.parent_self_errors.len());
        let outer = (self.unsupported.take(), self.checked_code.replace((block, None)));
        let typed = self.typed(block, Pt::Any, ctx.with_owner(dummy));
        self.report_parent_self_errors_since(self_mark, mark);
        let first_refusal = std::mem::replace(&mut self.checked_code, outer.1).and_then(|(_, n)| n);
        let refused = std::mem::replace(&mut self.unsupported, outer.0);
        let end = first_refusal.unwrap_or(self.diags.items.len()).max(mark);
        let errors = self.diags.items[mark..end].iter().filter(|d| d.level == Level::Error).count();
        let listed = match first_refusal {
            None => code_errors(&self.diags.items[mark..], ErrorKind::Typer),
            Some(_) => None,
        };
        self.expansion_errors.truncate(expansion_mark);
        let undone = refused.is_none() && self.diags.items[end..].iter().any(|d| d.level == Level::Error);
        if errors == 0 && self.unsupported.is_none() {
            let span = self.ast.span(block);
            self.unsupported = refused.or_else(|| undone.then(|| (span, UNDONE_REFUSAL.to_owned())));
        }
        if let (Some((_, first)), Some(f)) = (&mut self.checked_code, first_refusal) {
            *first = Some(first.unwrap_or(mark).min(f).min(mark));
        }
        self.retract_checked_code_diags(mark);
        self.erasure_diags.items.truncate(erasure_mark);
        match errors {
            0 => Ok(typed),
            _ => Err(listed),
        }
    }

    /// The root of the code of `typeChecks` or of the unit with a tree from the start to the end of
    /// `span` under it, and the trees from it down to the innermost such tree.
    pub fn mismatch_path(&self, span: syntax::ast::Span) -> Option<(NodeId, Vec<NodeId>)> {
        let mut path = Vec::new();
        let mut roots = self.checked_code.map(|(r, _)| r).into_iter().chain([self.unit]);
        let root = roots.find(|&r| super::mismatch_context::node_path(self.ast, r, span, &mut path))?;
        Some((root, path))
    }

    /// `MissingIdent` for identifier `id` named `name` of the code of `typeChecks`, outside a
    /// pattern, if no binding of all levels of `ctx` has its name; `None` otherwise. With a binding
    /// of a name close to it, which dotty's hint may suggest, the messages of the code are not
    /// listed.
    pub fn unbound_in_checked_code(&mut self, id: NodeId, name: TName, ctx: Ctx) -> Option<TNodeId> {
        if ctx.mode.is(Mode::PATTERN) || !self.in_checked_code(id) {
            return None;
        }
        let text = self.text(name.name).to_owned();
        let b = self.bindings(ctx)?;
        let names: Vec<&str> = b
            .found
            .iter()
            .map(|(n, ..)| n)
            .chain(&b.left_out)
            .chain(&b.unknown)
            .map(String::as_str)
            .collect();
        if names.iter().any(|&n| n == text || n.trim_end_matches('$') == text) {
            return None;
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        let hinted = names.iter().any(|&n| close(&units, n) || close(&units, n.trim_end_matches('$')));
        let error = self.error(id, super::errors::not_found(&text, name.is_type, ""));
        if hinted {
            self.unlisted_messages();
        }
        Some(error)
    }

    /// Whether tree `id` is in the code of `typeChecks` being typed.
    pub fn in_checked_code(&self, id: NodeId) -> bool {
        self.checked_code.is_some_and(|(root, _)| self.ast.exists_subtree(root, &|_, n| n == id))
    }

    /// Marks the messages of the code of `typeChecks` reported so far as not certain, as a
    /// refusal does, so that `typeCheckErrors` does not list them.
    pub fn unlisted_messages(&mut self) {
        let reported = self.diags.items.len();
        if let Some((_, first)) = &mut self.checked_code {
            *first = Some(first.map_or(reported, |f| f.min(reported)));
        }
    }

    /// Whether no implicit can have type `formal`, searched in the code of `typeChecks` in `ctx`
    /// for method `meth` applied in `tree`, not an implicit, an extension method only where no
    /// view may give its receiver its name: a fully defined class type of the unit, not a
    /// function, in a unit that derives no instance, where each implicit of the unit but its
    /// parameters, of `ctx` and of the implicit scope of `formal` is of a class not deriving from
    /// it or of another monomorphic type.
    pub fn unsupplied_in_checked_code(
        &mut self,
        formal: TypeId,
        (meth, tree): (Option<SymbolId>, TNodeId),
        ctx: Ctx,
    ) -> bool {
        let Some((root, _)) = self.checked_code else { return false };
        let Some(m) = meth else { return false };
        let flags = self.u.symbol(m).flags;
        if [GIVEN, IMPLICIT].into_iter().any(|f| flags.has(f))
            || flags.has(EXTENSION) && !self.unviewed_receiver(tree, m, ctx)
            || self.u.by_name(formal).is_some()
            || !self.is_fully_defined(formal)
        {
            return false;
        }
        let Some(c) = self.types().direct_class(formal) else { return false };
        if !self.syms.flags.contains_key(&c) || self.u.is_module_class(c) {
            return false;
        }
        let function = self.u.linearization(c).into_iter().any(|b| {
            let name = self.u.full_name(b);
            name.starts_with("scala.Function") || name.starts_with("scala.ContextFunction")
        });
        let derives = |ast: &Ast, n: NodeId| matches!(ast.tree(n), Tree::Template { derived: Some(_), .. });
        if function || self.ast.exists_subtree(self.unit, &derives) || self.ast.exists_subtree(root, &derives)
        {
            return false;
        }
        let mut implicits: Vec<SymbolId> = (self.syms.flags.keys().copied())
            .filter(|&s| {
                let sym = self.u.symbol(s);
                sym.kind.is_term()
                    && sym.kind != Kind::Param
                    && (sym.flags.has(IMPLICIT) || sym.flags.has(GIVEN))
            })
            .collect();
        let (Ok(visible), Ok(scope)) =
            (self.contextual_implicits(ctx, &mut |_, _| true), self.implicit_scope(formal))
        else {
            return false;
        };
        implicits.extend(visible.into_iter().flatten().chain(scope).map(|c| c.sym));
        implicits.into_iter().all(|s| self.cannot_supply(s, c, formal))
    }

    /// Whether extension method `m`, applied in `tree` to its receiver, is a call that no implicit
    /// view or extension method of the implicit scope may replace for the receiver's type.
    fn unviewed_receiver(&mut self, tree: TNodeId, m: SymbolId, ctx: Ctx) -> bool {
        let T::Apply { args, .. } = *self.tpd.tree(tree) else { return false };
        let [receiver] = self.tpd.items(args)[..] else { return false };
        let tpe = self.tpd.tpe(receiver);
        let Some((q, site)) = self.member_site(tpe) else { return false };
        let name = self.u.symbol(m).name.clone();
        !self.may_view_member(q, site, &name, ctx)
    }

    /// Whether implicit `s` is of a class not deriving from `c`, or of a monomorphic type other
    /// than `formal`.
    fn cannot_supply(&mut self, s: SymbolId, c: SymbolId, formal: TypeId) -> bool {
        let (mut t, mut poly) = (self.u.info(s), false);
        loop {
            t = match *self.u.ty(t) {
                Type::Poly { result, .. } => {
                    poly = true;
                    result
                }
                Type::Method { result, .. } => result,
                _ => break,
            };
        }
        let t = self.u.widen(t);
        let t = self.u.dealias(t);
        let Some(class) = self.types().direct_class(t) else { return false };
        !self.u.derives_from(class, c) || !poly && self.is_fully_defined(t) && !self.u.is_subtype(t, formal)
    }
}
