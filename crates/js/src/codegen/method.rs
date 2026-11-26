// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Method definitions and their parameters (dotty's `genMethod`, `genMethodDef`,
//! `genParamDef`).

use super::class_info::{INLINE_ANNOTATION, NOINLINE_ANNOTATION};
use super::{Gen, ir, unsupported};
use lower::Result;
use names::nme;
use sjsir::{
    LabelName, LocalIdent, LocalName, MemberFlags, MemberNamespace, MethodDef, OptimizerHints, ParamDef,
    Position, Tree, TreeKind, Type, Version,
};
use tasty::SymbolId;
use tasty::tags::{PRIVATE, STATIC};
use typer::tpd::{TNodeId, Tree as T};

/// The state of the method being generated, saved around a nested one.
struct MethodState {
    method: Option<SymbolId>,
    this_local: Option<String>,
    module_initialized: bool,
}

impl Gen<'_, '_> {
    /// Generates method definition `dd` in a new local name scope; `None` for none in the IR.
    pub fn gen_method(&mut self, dd: TNodeId) -> Result<Option<MethodDef>> {
        let outer = std::mem::take(&mut self.locals);
        let out = self.gen_method_in_scope(dd, None);
        self.locals = outer;
        out
    }

    /// Generates method definition `dd` in the current local name scope, `this` standing for
    /// local `this_local` if given (dotty's `genMethodWithCurrentLocalNameScope`): abstract
    /// without body, a constructor, or a method of its namespace.
    pub fn gen_method_in_scope(
        &mut self,
        dd: TNodeId,
        this_local: Option<String>,
    ) -> Result<Option<MethodDef>> {
        let sym = self.l.tpd.sym(dd).expect("a method's symbol");
        let outer = MethodState {
            method: self.method.replace(sym),
            this_local: std::mem::replace(&mut self.this_local, this_local),
            module_initialized: std::mem::replace(&mut self.module_initialized, false),
        };
        let out = self.gen_method_def(dd, sym);
        self.method = outer.method;
        self.this_local = outer.this_local;
        self.module_initialized = outer.module_initialized;
        out.map(Some)
    }

    fn gen_method_def(&mut self, dd: TNodeId, sym: SymbolId) -> Result<MethodDef> {
        let T::DefDef { rhs, .. } = *self.l.tpd.tree(dd) else { unreachable!("a method") };
        let pos = self.pos_of(dd);
        let name = self.method_ident(sym, &pos)?;
        let original_name = self.original_name_of(sym);
        let args = self.gen_params(dd, sym)?;
        let constructor = self.is_class_constructor(sym);
        let trait_init = self.l.u.is_constructor(sym) && !constructor;
        let result_type = match self.l.u.is_constructor(sym) {
            true => Type::Void,
            false => {
                let result = self.l.u.erased_method(sym).1;
                self.ir_type(&result)?
            }
        };
        let mut m = MethodDef {
            flags: MemberFlags::default(),
            name,
            original_name,
            args,
            result_type,
            body: None,
            optimizer_hints: OptimizerHints::default(),
            version: Version::Unversioned,
            pos,
        };
        if trait_init && rhs.is_none() {
            m.pos = Position::none();
            m.body = Some(Tree::skip(Position::none()));
            return Ok(m);
        }
        let Some(rhs) = rhs else { return Ok(m) };
        m.optimizer_hints = self.method_hints(sym);
        if constructor {
            m.flags = m.flags.with_namespace(MemberNamespace::Constructor);
            m.body = Some(self.gen_stat(rhs)?);
            return Ok(m);
        }
        let flags = self.l.u.symbol(sym).flags;
        let js_class = self.class.is_some_and(|c| self.is_non_native_js_class(c));
        m.flags = m.flags.with_namespace(match (flags.has(STATIC) || js_class, flags.has(PRIVATE)) {
            (true, true) => MemberNamespace::PrivateStatic,
            (true, false) => MemberNamespace::PublicStatic,
            (false, true) => MemberNamespace::Private,
            (false, false) => MemberNamespace::Public,
        });
        m.pos = self.pos_of(rhs);
        if js_class && !flags.has(STATIC) {
            let this = self.js_this_param(&m.pos)?;
            m.args.insert(0, this);
        }
        let body = match m.result_type {
            Type::Void => self.gen_stat(rhs)?,
            _ => self.gen_expr(rhs)?,
        };
        m.body = Some(self.labeled_if_returned(m.result_type.clone(), body, &m.pos)?);
        Ok(m)
    }

    /// Wraps `body` in the label of the method's `return`s if one leaves it (dotty's
    /// `makeLabeledIfRequiresEnclosingReturn`).
    pub fn labeled_if_returned(&mut self, tpe: Type, body: Tree, pos: &Position) -> Result<Tree> {
        Ok(match self.locals.return_label.clone() {
            None => body,
            Some(label) => {
                let label = ir(LabelName::new(label))?;
                Tree::new(TreeKind::Labeled { label, tpe, body: Box::new(body) }, pos.clone())
            }
        })
    }

    /// Generates the parameters of method definition `dd` of method `sym`, typed as its
    /// erased signature.
    /// Generates the parameters of method definition `dd` of method `sym`.
    pub fn gen_params(&mut self, dd: TNodeId, sym: SymbolId) -> Result<Vec<ParamDef>> {
        let params = self.term_params(dd);
        let (types, _) = self.l.u.erased_method(sym);
        if params.len() != types.len() {
            return unsupported(self.l.tpd.span(dd), "parameters other than the method type's on Scala.js");
        }
        let super_accessor =
            self.l.u.symbol(sym).name.contains(names::name_kinds::SUPER_PREFIX) && !self.l.is_bridge(sym);
        let synthetic = self.l.mixed_in_from(sym).is_some() || super_accessor;
        let mut out = Vec::new();
        for (p, t) in params.into_iter().zip(types) {
            let s = self.l.tpd.sym(p).expect("a parameter's symbol");
            let pos = if synthetic { Position::none() } else { self.pos_of(p) };
            let name = self.local_ident(s, &pos)?;
            let original_name = self.original_local_name(s);
            let ptpe = self.ir_type(&t)?;
            out.push(ParamDef { name, original_name, ptpe, mutable: false, pos });
        }
        Ok(out)
    }

    /// Lists the value parameters of method definition `dd`.
    pub fn term_params(&self, dd: TNodeId) -> Vec<TNodeId> {
        let T::DefDef { paramss, .. } = *self.l.tpd.tree(dd) else { unreachable!("a method") };
        let clauses = self.l.tpd.clause_items(paramss).iter().flat_map(|&c| self.l.tpd.items(c));
        clauses.filter(|&&p| matches!(self.l.tpd.tree(p), T::ValDef { .. })).copied().collect()
    }

    /// Determines the optimizer hints of method `m`: inline if annotated so or a lambda's body,
    /// noinline if annotated so; a mixin forwarder has the annotations of the trait method it
    /// calls.
    fn method_hints(&mut self, m: SymbolId) -> OptimizerHints {
        let annotated = self.l.mixed_in_from(m).unwrap_or(m);
        let mut hints = OptimizerHints::default();
        if self.l.u.is_annotated(annotated, INLINE_ANNOTATION) || self.is_anonymous_function(m) {
            hints = hints.with_inline();
        }
        if self.l.u.is_annotated(annotated, NOINLINE_ANNOTATION) {
            hints = hints.with_noinline();
        }
        hints
    }

    /// Tells whether method `m` is the body of a lambda (dotty's `isAnonymousFunction`).
    pub fn is_anonymous_function(&self, m: SymbolId) -> bool {
        self.l.u.symbol(m).name.contains(nme::ANON_FUN)
    }

    /// Returns the identifier of local `s`, a fresh name the first time.
    pub fn local_ident(&mut self, s: SymbolId, pos: &Position) -> Result<LocalIdent> {
        Ok(LocalIdent { name: self.local_name(s)?, pos: pos.clone() })
    }

    /// Returns the name of local `s`, a fresh one the first time (dotty's `encodeLocalSymName`).
    pub fn local_name(&mut self, s: SymbolId) -> Result<LocalName> {
        let name = self.l.u.symbol(s).name.clone();
        ir(LocalName::new(self.locals.of_symbol(s, &name)))
    }

    /// Determines the source name of local `s` if its IR name differs (dotty's
    /// `originalNameOfLocal`).
    pub fn original_local_name(&mut self, s: SymbolId) -> sjsir::OriginalName {
        let name = self.l.u.symbol(s).name.clone();
        let ir_name = self.locals.of_symbol(s, &name);
        (name != ir_name).then(|| name.into())
    }
}
