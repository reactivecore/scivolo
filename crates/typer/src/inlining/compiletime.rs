// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala
//! The operations of `scala.compiletime` that reduce without their bodies, and `error` (dotty's
//! `InlineCall.expand` intrinsics, `Inliner.issueError`).

use super::unsupported::SECOND_ERROR;
use super::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T, constant_type_of};
use names::nme;
use syntax::ast::constant::Constant as C;
use syntax::ast::{Span, TName};
use tasty::{Kind, SymbolId, Type};

/// The error of `requireConst` of a value that is not constant, before the value shown.
const NOT_CONSTANT: &str = "expected a constant value but found: ";

impl Inlining<'_> {
    /// The name of the `scala.compiletime` operation `call` calls, if it calls one.
    pub fn compiletime_op(&self, call: TNodeId) -> Option<String> {
        let meth = self.tpd.sym(self.tpd.meth_part(call))?;
        let owner = self.u.symbol(meth).owner?;
        let package = self.u.symbol(owner).owner?;
        let name = &self.u.symbol(meth).name;
        let ours = crate::defn::is_named_package_object(self.u, owner)
            && match self.u.full_name(package).as_str() {
                "scala.compiletime" => true,
                "scala.compiletime.testing" => name == "typeChecks" || name == "typeCheckErrors",
                _ => false,
            };
        ours.then(|| self.u.symbol(meth).name.clone())
    }

    /// What `call`, owned by `owner`, of `scala.compiletime` operation `op` reduces to without its
    /// body, if it does; an implicit it summons with its inline calls expanded.
    pub fn intrinsic(
        &mut self,
        op: Option<&str>,
        call: TNodeId,
        owner: SymbolId,
    ) -> Result<Option<TNodeId>, Unsupported> {
        let Some(op) = op else { return Ok(None) };
        let span = self.tpd.span(call);
        let (targs, vargss) = self.call_args(call);
        let arg = match vargss.as_slice() {
            [args] if args.len() == 1 => Some(args[0]),
            _ => None,
        };
        let targ = (targs.len() == 1).then(|| targs[0]);
        Ok(Some(match (op, arg, targ) {
            ("requireConst", Some(arg), _) => {
                if !self.is_constant_value(arg) {
                    self.not_constant(arg)?;
                }
                let tpe = self.u.class_ref(crate::defn::UNIT);
                self.tpd.node(T::Literal { value: C::Unit }, span, Some(tpe), None)
            }
            ("codeOf", Some(arg), _) => self.code_of(arg, span)?,
            ("typeChecks", Some(arg), _) => {
                let (_, errors) = self.checked_errors(arg, owner, span)?;
                self.literal(C::Boolean(errors.is_some_and(|e| e.is_empty())), span)
            }
            ("typeCheckErrors", Some(arg), _) => match self.checked_errors(arg, owner, span)? {
                (code, Some(errors)) => self.error_values(&code, &errors, span)?,
                (_, None) => return Err((span, "typeCheckErrors of code with errors it cannot list").into()),
            },
            ("constValue", _, Some(t)) => {
                let tpe = self.tpd.tpe(t);
                let value =
                    self.const_value(tpe).ok_or((span, "constValue of a type that is not constant"))?;
                self.literal(value, span)
            }
            ("constValueOpt", _, Some(t)) => self.const_value_opt(t, span)?,
            ("summonInline", _, Some(t)) => {
                let (tpe, at) = (self.tpd.tpe(t), self.tpd.span(t).start_pos());
                match self.summon_open(tpe, at)? {
                    Some(found) => self.transform(found, owner)?,
                    None => self.missing_summoned(tpe, at, span)?,
                }
            }
            ("constValueTuple", _, Some(t)) => self.tuple_intrinsic(t, None, span)?,
            ("summonAll", _, Some(t)) => self.tuple_intrinsic(t, Some(owner), span)?,
            _ => return Ok(None),
        }))
    }

    /// The type arguments of `call` and its value arguments, clause by clause.
    fn call_args(&self, call: TNodeId) -> (Vec<TNodeId>, Vec<Vec<TNodeId>>) {
        let (mut t, mut targs, mut vargss) = (call, Vec::new(), Vec::new());
        loop {
            match *self.tpd.tree(t) {
                T::Apply { fun, args } => {
                    vargss.insert(0, self.tpd.items(args).to_vec());
                    t = fun;
                }
                T::TypeApply { fun, args } => {
                    targs = self.tpd.items(args).to_vec();
                    t = fun;
                }
                _ => return (targs, vargss),
            }
        }
    }

    /// Whether `t` is constant by its type, or an inlined argument ascribed one (dotty's
    /// `ConstantValue` in `requireConst`).
    fn is_constant_value(&mut self, t: TNodeId) -> bool {
        let inner = match *self.tpd.tree(t) {
            T::Inlined { bindings, expansion, .. } if bindings.is_empty() => {
                match *self.tpd.tree(expansion) {
                    T::Typed { expr, .. } => expr,
                    _ => t,
                }
            }
            _ => t,
        };
        [t, inner]
            .iter()
            .any(|&x| self.tpd.get(x).tpe.is_some_and(|tpe| self.constant_of_type(tpe).is_some()))
    }

    /// Reports that argument `arg` of `requireConst` is not constant, at the outermost call if the
    /// call was inlined; refused for an argument it does not show.
    fn not_constant(&mut self, arg: TNodeId) -> Result<(), Unsupported> {
        let span = self.tpd.span(arg);
        let shown = self.code(arg, false).ok_or((span, "requireConst of a value it does not show"))?;
        let at = if self.depth == 0 { span } else { self.outermost_span };
        self.count_speculative_error();
        self.host.inlined_error(at, span, format!("{NOT_CONSTANT}{shown}").into());
        Ok(())
    }

    pub fn literal(&mut self, value: C, span: Span) -> TNodeId {
        let tpe = constant_type_of(self.u, &value);
        self.tpd.node(T::Literal { value }, span, Some(tpe), None)
    }

    /// `Some(c)` for the constant `c` of type argument `t`.
    fn const_value_opt(&mut self, t: TNodeId, span: Span) -> Result<TNodeId, Unsupported> {
        let tpe = self.tpd.tpe(t);
        let Some(value) = self.const_value(tpe) else {
            return Err((span, "constValueOpt of a type that is not constant").into());
        };
        let some = self.scala_member("Some", Kind::Class).ok_or((span, crate::defn::SOME))?;
        let ctor = self
            .u
            .decl(some, nme::CONSTRUCTOR)
            .ok()
            .and_then(|d| d.first().copied())
            .ok_or((span, "Some"))?;
        let literal = self.literal(value, span);
        let elem = self.tpd.tpe(literal);
        let at = span.start_pos();
        let tycon = crate::defn::type_ref(self.u, some);
        let tpt = self.tpd.node(T::TypeTree { inferred: false }, at, Some(tycon), None);
        let new = self.tpd.node(T::New { tpt }, at, Some(tycon), None);
        let ctor_ref = self.u.intern_type(Type::Sym(Some(tycon), ctor));
        let name = self.term_name(ctor);
        let select = self.tpd.node(T::Select { qualifier: new, name }, at, Some(ctor_ref), Some(ctor));
        let applied = crate::defn::applied(self.u, some, vec![elem]);
        let binder = self.u.fresh_binder();
        let params = [(self.u.intern_name(nme::VALUE), elem)];
        let method = self.u.intern_method(binder, &params, applied, false, false);
        let targ = self.tpd.node(T::TypeTree { inferred: false }, at, Some(elem), None);
        let targs = self.tpd.list(&[targ]);
        let type_apply = self.tpd.node(T::TypeApply { fun: select, args: targs }, at, Some(method), None);
        let args = self.tpd.list(&[literal]);
        Ok(self.tpd.node(T::Apply { fun: type_apply, args }, span.to_synthetic(), Some(applied), None))
    }

    /// The member `name` of kind `kind` of package `scala`.
    pub fn scala_member(&mut self, name: &str, kind: Kind) -> Option<SymbolId> {
        let scala = self.u.package("scala")?;
        self.u.decl(scala, name).ok()?.into_iter().find(|&s| self.u.symbol(s).kind == kind)
    }

    pub fn term_name(&mut self, s: SymbolId) -> TName {
        TName { name: self.names.intern(&self.u.symbol(s).name.clone()), is_type: false }
    }

    /// Reports the message of `call` of `error` at the outermost call.
    pub fn issue_error(&mut self, call: TNodeId) -> Result<(), Unsupported> {
        let (_, vargss) = self.call_args(call);
        let [args] = vargss.as_slice() else { return Ok(()) };
        let [msg] = args.as_slice() else { return Ok(()) };
        let tpe = self.tpd.tpe(*msg);
        let Some(C::String(text)) = self.constant_of_type(tpe) else {
            return Err(
                (self.tpd.span(*msg), "compiletime.error with a message that is not a literal").into()
            );
        };
        if std::mem::replace(&mut self.reported, true) {
            return Err((self.tpd.span(call), SECOND_ERROR).into());
        }
        let text = String::from_utf16_lossy(&text);
        self.error(self.outermost_span, text);
        Ok(())
    }
}
