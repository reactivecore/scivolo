// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! Splices and quotes of macro bodies, read as dotty types them: `${ e }` as
//! `scala.quoted.runtime.Expr.splice[T](e)`, `'{ e }` as `scala.quoted.runtime.Expr.quote[T](e)`.

use super::{Refusal, Unpickler};
use crate::defn::ref_type;
use crate::tpd::{TNodeId, Tree as T};
use names::tpnme;
use syntax::ast::TName;
use tasty::tags::{CASE, EXPLICITtpt, GIVEN, INLINE, MACRO, OBJECT};
use tasty::{Flags, Kind, NodeId, Symbol, SymbolId, Type};

const NO_RUNTIME: Refusal = "a library without scala.quoted.runtime.Expr";

/// The method of `scala.quoted.runtime.Expr` a splice calls.
const SPLICE: &str = "splice";

/// The method of `scala.quoted.runtime.Expr` a splice in a quote calls in TASTy before 3.5.
const NESTED_SPLICE: &str = "nestedSplice";
const PATTERN_SHAPE: Refusal = "a quote pattern of another shape read from TASTy";

impl Unpickler<'_> {
    /// Whether quotes and splices are read: in a macro's body, or in a whole file.
    pub fn reads_quotes(&self) -> bool {
        self.stubs.is_some() || self.u.symbol(self.meth).flags.has(MACRO)
    }

    /// Whether quotes and splices outside quote patterns are read: also in an inline method's body.
    pub fn reads_staged(&self) -> bool {
        self.reads_quotes() || self.u.symbol(self.meth).flags.has(INLINE)
    }

    /// `SPLICE`.
    pub fn splice(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        self.runtime_call(id, SPLICE, -1)
    }

    /// `QUOTE`.
    pub fn quote(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        self.runtime_call(id, "quote", 1)
    }

    /// `QUOTEPATTERN`: `'{ body }` or `'[ body ]` matched with `quotes`, with its type bindings,
    /// which its case defined.
    pub fn quote_pattern(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let k = self.kids(id);
        let [body, quotes, tpe, bindings @ ..] = &k[..] else { return Err(PATTERN_SHAPE) };
        let bindings = bindings.iter().map(|&b| self.tpt(b)).collect::<Result<Vec<_>, _>>()?;
        for &b in &bindings {
            self.pattern_given(b)?;
        }
        let quotes = self.term(*quotes)?;
        self.level += 1;
        let body = match self.tag(*body) {
            EXPLICITtpt => self.tpt(*body),
            _ => self.term(*body),
        };
        self.read_quote_annotations();
        self.level -= 1;
        let body = body?;
        self.mark_from_above(body, 1, &bindings)?;
        let (tpe, bindings) = (self.ty(*tpe), self.tpd.list(&bindings));
        Ok(self.bare(T::QuotePattern { bindings, body, quotes }, Some(tpe), None))
    }

    /// Defines the given `t$givenN: Type[t]` the encoding of a quote pattern binds for its type
    /// variable `binding`, numbered after those of the same name before (dotty's
    /// `QuotePatterns.encode`).
    fn pattern_given(&mut self, binding: TNodeId) -> Result<(), Refusal> {
        let t = self.tpd.sym(binding).ok_or(PATTERN_SHAPE)?;
        let stem = format!("{}$given", self.u.symbol(t).name);
        let numbered = |n: &str| n.strip_prefix(&stem).is_some_and(|d| d.parse::<u32>().is_ok());
        let before = self.tpd.pattern_givens().filter(|&g| numbered(&self.u.symbol(g).name)).count();
        let name = format!("{stem}{}", before + 1);
        let name_kind = tasty::NameKind::unique(names::name_kinds::PAT_MAT_GIVEN_VAR, before as u32 + 1);
        let given = self.u.define(Symbol {
            name,
            kind: Kind::Val,
            owner: Some(self.owner),
            flags: Flags::default().with(GIVEN).with(CASE),
            target: None,
            is_extern: false,
            name_kind: name_kind.unwrap_or_default(),
            decls: Vec::new(),
            tree: None,
        });
        self.u.unenter(given);
        let tycon = self.u.class_ref(tasty::defn::QUOTED_TYPE);
        let arg = self.u.intern_type(Type::Sym(None, t));
        let info = self.u.intern_applied(tycon, &[arg]);
        self.u.set_info(given, info);
        self.tpd.set_pattern_given(t, given);
        Ok(())
    }

    /// `SPLICEPATTERN`: `$body`, or `$body[typeargs](args)`.
    pub fn splice_pattern(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let k = self.kids(id);
        let [body, tpe, rest @ ..] = &k[..] else { return Err(PATTERN_SHAPE) };
        self.level -= 1;
        let body = self.term(*body);
        self.level += 1;
        let body = body?;
        let (mut typeargs, mut args) = (Vec::new(), Vec::new());
        for &a in rest {
            match self.tag(a) {
                EXPLICITtpt => typeargs.push(self.tpt(a)?),
                _ => args.push(self.term(a)?),
            }
        }
        let tpe = self.ty(*tpe);
        let (typeargs, args) = (self.tpd.list(&typeargs), self.tpd.list(&args));
        Ok(self.bare(T::SplicePattern { body, typeargs, args }, Some(tpe), None))
    }

    /// The type tree `T` if `fun` is `nestedSplice[T](quotes)`, the call a nested splice of TASTy
    /// before 3.5, `nestedSplice[T](quotes)(content)`, applies to its content.
    pub fn nested_splice_type(&mut self, fun: TNodeId) -> Result<Option<TNodeId>, Refusal> {
        let &T::Apply { fun: inner, args: quotes } = self.tpd.tree(fun) else { return Ok(None) };
        if self.tpd.items(quotes).len() != 1 {
            return Ok(None);
        }
        let &T::TypeApply { fun: method, args: targs } = self.tpd.tree(inner) else { return Ok(None) };
        let (Some(method), &[tpt]) = (self.tpd.sym(method), self.tpd.items(targs)) else { return Ok(None) };
        if self.u.symbol(method).name != NESTED_SPLICE || self.runtime_sym(NESTED_SPLICE)? != method {
            return Ok(None);
        }
        Ok(Some(tpt))
    }

    /// `splice[T](content)` of a nested splice of type tree `tpt` (dotty's `nestedSpliceExpr`).
    pub fn nested_splice(&mut self, tpt: TNodeId, content: TNodeId) -> Result<TNodeId, Refusal> {
        self.runtime_applied(SPLICE, content, tpt)
    }

    /// `scala.quoted.runtime.Expr.<name>[T](e)` of the expression and type tree at `id`, the
    /// expression read at the staging level `step` changes.
    fn runtime_call(&mut self, id: NodeId, name: &str, step: i32) -> Result<TNodeId, Refusal> {
        let k = self.kids(id);
        self.level += step;
        let arg = self.term(k[0]);
        if step > 0 {
            self.read_quote_annotations();
        }
        self.level -= step;
        let (arg, tpt) = (arg?, self.tpt(k[1])?);
        self.runtime_applied(name, arg, tpt)
    }

    /// `scala.quoted.runtime.Expr.<name>[T](arg)`, `T` the type of `tpt`.
    fn runtime_applied(&mut self, name: &str, arg: TNodeId, tpt: TNodeId) -> Result<TNodeId, Refusal> {
        let fun = self.runtime_expr(name)?;
        let tpe = self.type_apply_type(fun, &[tpt])?;
        let targs = self.tpd.list(&[tpt]);
        let fun = self.bare(T::TypeApply { fun, args: targs }, Some(tpe), None);
        let tpe = self.apply_type(fun, &[arg])?;
        let args = self.tpd.list(&[arg]);
        Ok(self.bare(T::Apply { fun, args }, Some(tpe), None))
    }

    /// A reference to method `name` of object `scala.quoted.runtime.Expr`.
    fn runtime_expr(&mut self, name: &str) -> Result<TNodeId, Refusal> {
        let (pkg, module) = self.runtime_module()?;
        let sym = self.runtime_sym(name)?;
        let pkg = self.u.intern_type(Type::Package(pkg));
        let module = ref_type(self.u, Some(pkg), module);
        let tpe = ref_type(self.u, Some(module), sym);
        let name = TName { name: self.names.intern(name), is_type: false };
        Ok(self.bare(T::Ident { name }, Some(tpe), Some(sym)))
    }

    /// Method `name` of object `scala.quoted.runtime.Expr`.
    fn runtime_sym(&mut self, name: &str) -> Result<SymbolId, Refusal> {
        let (_, module) = self.runtime_module()?;
        let class = self.u.module_class(module).ok_or(NO_RUNTIME)?;
        let found = self.u.decls_named(class, name);
        let [sym] = found[..] else { return Err(NO_RUNTIME) };
        Ok(sym)
    }

    /// Package `scala.quoted.runtime` and its object `Expr`.
    fn runtime_module(&mut self) -> Result<(SymbolId, SymbolId), Refusal> {
        let pkg = self.u.package("scala.quoted.runtime").ok_or(NO_RUNTIME)?;
        let decls = self.u.decls_named(pkg, tpnme::EXPR);
        let is_module =
            |u: &tasty::Universe, s| u.symbol(s).kind == Kind::Val && u.symbol(s).flags.has(OBJECT);
        let module = decls.into_iter().find(|&s| is_module(self.u, s)).ok_or(NO_RUNTIME)?;
        Ok((pkg, module))
    }
}
