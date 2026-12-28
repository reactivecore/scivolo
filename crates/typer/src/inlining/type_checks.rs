// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala
//! `scala.compiletime.testing.typeChecks` and `typeCheckErrors` (dotty's `Inlines.Intrinsics`).

use super::{CHECKED_SOURCE, CheckedCall, CheckedErrors, ErrorKind, Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::{Refusal, RefusalKind};
use syntax::ast::Span;
use syntax::ast::constant::Constant as C;
use syntax::source::SourceFile;
use tasty::tags::INLINE;
use tasty::{Kind, SymbolId};

/// The error for code of `typeChecks` that is not a constant string, before the argument shown.
const NOT_CONSTANT: &str = "argument to compileError must be a statically known String";

impl Inlining<'_> {
    /// The constant string `code` of `typeChecks(code)` and the errors of parsing, typing it in
    /// the context of the outermost call inside the imports of the code being expanded, and
    /// expanding it; for code that is not a constant string, no errors after reporting one.
    pub fn checked_errors(
        &mut self,
        arg: TNodeId,
        owner: SymbolId,
        span: Span,
    ) -> Result<(String, CheckedErrors), Unsupported> {
        let Some(code) = self.checked_code(arg, owner, span)? else {
            return Ok((String::new(), Some(Vec::new())));
        };
        let ctx = self.ctx.ok_or((span, "typeChecks without the call's context"))?;
        let ctx = self.phase_ctx(ctx);
        let ctx = self.within_imports(ctx);
        let mark = self.host.error_count();
        let in_expansion = self.depth > 0 || !self.typer_calls.is_empty();
        let enclosing_call = self.enclosing_call.or(in_expansion.then_some(self.outermost_span));
        let at = if span.is_in_other_source() { self.outermost_span } else { span };
        let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
        let around = self.host.checked_call();
        let is_nested = around.code.is_some() || around.is_nested;
        let here = [enclosing_call, Some(at)].into_iter().flatten().find(|s| !s.is_in_other_source());
        let outer_call = self.host.set_checked_call(CheckedCall {
            within: enclosing_call.filter(|&c| c != span),
            calling: around.calling.or(here),
            code: (!is_nested).then(|| code.as_str().into()),
            is_nested,
        });
        let typed = self.host.typed_code(lent, &code, (ctx, at));
        let errors = match typed {
            Ok(typed) => {
                let (bodies, with_inits) = (self.bodies.clone(), self.with_inits.clone());
                let parts = ((&mut *self.u, &mut *self.tpd), (&mut *self.names, &mut *self.fresh));
                let enclosing = self.enclosing.clone();
                let mut inlining = Inlining::new(parts.0, parts.1, &mut *self.host, false);
                (inlining.bodies, inlining.with_inits) = (bodies, with_inits);
                inlining.enclosing = enclosing;
                inlining.checked = true;
                inlining.enclosing_call = enclosing_call;
                let calling = around.calling.or(here).unwrap_or(self.outermost_span);
                let unreported = |u: Unsupported| match u.refusal.kind {
                    RefusalKind::Suspended => Unsupported { at: calling, ..u },
                    _ => Unsupported { refusal: Refusal { error: None, ..u.refusal }, ..u },
                };
                let expanded = inlining.transform(typed, owner).map_err(unreported);
                let error_sources = std::mem::take(&mut inlining.error_sources);
                self.host.set_checked_call(outer_call);
                expanded?;
                self.error_sources = error_sources;
                self.host.errors_since(mark)
            }
            Err(errors) => {
                self.host.set_checked_call(outer_call);
                self.error_sources.clear();
                errors
            }
        };
        Ok((code, errors))
    }

    /// Determines the constant string the argument `arg` of `typeChecks` is, a call of an inline
    /// method in it expanded; `None` for another argument, after reporting an error.
    fn checked_code(
        &mut self,
        arg: TNodeId,
        owner: SymbolId,
        span: Span,
    ) -> Result<Option<String>, Unsupported> {
        let mut r = super::Reflect { u: &mut *self.u, tpd: &mut *self.tpd, names: &mut *self.names, span };
        let underlying = r.underlying(arg, &mut |r, s| r.tpd.definitions(s).last().copied());
        let mut code = self.stripped(underlying);
        let meth = self.tpd.sym(self.tpd.meth_part(code)).map(|m| self.u.symbol(m));
        if meth.is_some_and(|m| m.kind == Kind::Def && m.flags.has(INLINE)) {
            let outer = std::mem::replace(&mut self.force_inline, true);
            let inlined = self.transform(code, owner);
            self.force_inline = outer;
            code = inlined?;
        }

        if let Some(C::String(code)) = self.code_constant(code) {
            return Ok(Some(String::from_utf16_lossy(&code)));
        }
        let message = match self.code(underlying, false) {
            Some(shown) => format!("{NOT_CONSTANT} but was: {shown}"),
            None => NOT_CONSTANT.to_owned(),
        };
        self.error(self.tpd.span(self.stripped(underlying)), message);
        Ok(None)
    }

    /// The constant `t` is without typed, empty blocks and inlined trees without bindings, or
    /// its type's, folded (dotty's `ConstFold`).
    fn code_constant(&mut self, t: TNodeId) -> Option<C> {
        let code = self.stripped(t);
        self.fold_constants(code);
        match self.tpd.tree(code) {
            T::Literal { value } => Some(value.clone()),
            _ => self.constant_of_type(self.tpd.tpe(code)),
        }
    }

    fn stripped(&self, mut t: TNodeId) -> TNodeId {
        loop {
            t = match *self.tpd.tree(t) {
                T::Typed { expr, .. } => expr,
                T::Block { stats, expr } if stats.is_empty() => expr,
                T::Inlined { bindings, expansion, .. } if bindings.is_empty() => expansion,
                _ => return t,
            };
        }
    }

    /// The list of errors `typeCheckErrors(code)` returns for the errors `errors` of `code`:
    /// `List[Error](...)` of `Error(message, line, column, kind)` values, the last reported first
    /// as dotty's `Reporter.allErrors` lists them, empty for no errors (dotty's `packErrors`);
    /// an error in inlined code of the unit at its line there, one in inlined library code at the
    /// line `note_error_source` recorded; refused for an error elsewhere or of an unknown source.
    pub fn error_values(
        &mut self,
        code: &str,
        errors: &[super::CodeError],
        span: Span,
    ) -> Result<TNodeId, Unsupported> {
        let text = SourceFile::new(CHECKED_SOURCE, code);
        let testing = "_root_.scala.compiletime.testing";
        let mut values = Vec::new();
        for e in errors.iter().rev() {
            let mut noted = self.error_sources.iter().filter(|s| s.0 == e.at).map(|s| &s.1);
            let library = noted.next().map(|first| first.clone().filter(|_| noted.all(|l| l == first)));
            let (line, column) = match library {
                Some(Some(line)) if code_line(&text, e.at).is_none() => Some(line),
                Some(_) => None,
                None if e.at.is_in_other_source() => code_line(&text, e.at),
                None => self.host.source_line(e.at),
            }
            .ok_or((span, "typeCheckErrors of an error outside its code and the unit"))?;
            let line = line.trim_end_matches([' ', '\n']);
            let (message, line) = (quoted(&e.message), quoted(line));
            let kind = match e.kind {
                ErrorKind::Parser => "Parser",
                ErrorKind::Typer => "Typer",
            };
            values.push(format!("{testing}.Error({message}, {line}, {column}, {testing}.ErrorKind.{kind})"));
        }
        let list = format!("_root_.scala.collection.immutable.List[{testing}.Error]({})", values.join(", "));
        let ctx = self.ctx.ok_or((span, "typeCheckErrors without the call's context"))?;
        let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
        let typed = (self.host.typed_code(lent, &list, (ctx, span)))
            .map_err(|_| (span, "the errors of typeCheckErrors"))?;
        let list = self.stripped(typed);
        let mut todo = vec![list];
        while let Some(t) = todo.pop() {
            self.tpd.get_mut(t).span = span.to_synthetic();
            todo.extend(self.tpd.children(t));
            self.package_member_as_ident(t);
        }
        self.tpd.get_mut(list).span = span;
        Ok(list)
    }

    /// Makes `t` an identifier if it selects a member of a package, as `List` in
    /// `List.apply[Error](...)` (dotty's `ref` of a symbol whose prefix is elidable).
    fn package_member_as_ident(&mut self, t: TNodeId) {
        let T::Select { qualifier, name } = *self.tpd.tree(t) else { return };
        if self.tpd.get(qualifier).sym.is_some_and(|q| self.u.symbol(q).is_package()) {
            self.tpd.get_mut(t).tree = T::Ident { name };
        }
    }
}

/// The line of the code of `typeChecks`, `text`, that the point of `at` is in and the column of
/// the point; `None` for a point past its end.
fn code_line(text: &SourceFile, at: Span) -> Option<(String, usize)> {
    let offset = at.in_own_source().without_inlined_call().point();
    if offset as usize > text.text.len() {
        return None;
    }
    let start = text.line_to_offset(text.offset_to_line(offset)) as usize;
    let line = text.text[start..].lines().next().unwrap_or("");
    Some((line.to_owned(), text.column(offset)))
}

/// `s` as a string literal.
fn quoted(s: &str) -> String {
    let mut q = String::from("\"");
    s.chars().for_each(|c| tasty::escape(&mut q, c));
    q.push('"');
    q
}
