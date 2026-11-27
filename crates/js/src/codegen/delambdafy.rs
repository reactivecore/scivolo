// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The bodies of lambdas, which are inlined where they are used, and the calls of them (dotty's
//! `isDelambdafyTarget`, `consumeDelambdafyTarget`, `genApplyInline`).

use super::refs::Qualifier;
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{LocalIdent, LocalName, MethodDef, ParamDef, Position, Tree, TreeKind};
use std::collections::HashSet;
use tasty::SymbolId;
use tasty::tags::STATIC;
use typer::tpd::{TNodeId, Tpd, Tree as T};

/// The source name of `this`, which the receiver of an inlined body takes.
pub const THIS: &str = "this";

/// Lists `t` and the trees under it.
fn subtrees(tpd: &Tpd, t: TNodeId) -> Vec<TNodeId> {
    let mut out = vec![t];
    let mut i = 0;
    while i < out.len() {
        tpd.extend_traversed(out[i], &mut out);
        i += 1;
    }
    out
}

/// Collects the lambda bodies the anonymous classes of `classes` call, which stay methods: the
/// bodies of the SAM classes `ExpandSAMs` made (dotty's `anonFunctionsAccessedFromAnonFunClasses`).
pub fn called_from_anonymous_classes(g: &Gen, classes: &[TNodeId]) -> HashSet<SymbolId> {
    let mut out = HashSet::new();
    for &td in classes {
        let anonymous = |c: &SymbolId| g.l.u.symbol(*c).name.contains(names::nme::ANON_CLASS);
        let Some(c) = g.l.tpd.sym(td).filter(anonymous) else { continue };
        for t in subtrees(g.l.tpd, td) {
            let T::Apply { fun, .. } = *g.l.tpd.tree(t) else { continue };
            let Some(m) = g.l.tpd.sym(fun) else { continue };
            if g.is_anonymous_function(m) && g.l.u.symbol(m).owner != Some(c) {
                out.insert(m);
            }
        }
    }
    out
}

impl Gen<'_, '_> {
    /// Tells whether method `m` is the body of a lambda inlined where it is used (dotty's
    /// `isDelambdafyTarget`).
    pub fn is_delambdafy_target(&self, m: SymbolId) -> bool {
        self.is_anonymous_function(m) && !self.anon_class_targets.contains(&m)
    }

    /// Generates the definition of lambda body `m` used in `t`, `this` standing for local
    /// `this_local`; refuses a body of another class.
    pub fn gen_delambdafy_target(
        &mut self,
        m: SymbolId,
        this_local: Option<String>,
        t: TNodeId,
    ) -> Result<MethodDef> {
        let Some(dd) = self.delambdafy.remove(&m) else {
            return unsupported(self.l.tpd.span(t), "a lambda of another class on Scala.js");
        };
        Ok(self.gen_method_in_scope(dd, this_local)?.expect("a lambda's method"))
    }

    /// Generates call `t` of lambda body `fun` with `args` as its body after definitions of its
    /// receiver and parameters (dotty's `genApplyInline`); the body may use `js.await` where the
    /// call may.
    pub fn gen_apply_inline(&mut self, t: TNodeId, fun: TNodeId, args: &[TNodeId]) -> Result<Tree> {
        let pos = self.pos_of(t);
        let m = self.l.tpd.sym(fun).expect("a called method");
        if self.method.is_some_and(|c| self.await_methods.contains(&c)) {
            self.await_methods.insert(m);
        }
        let static_ = self.l.u.symbol(m).flags.has(STATIC);
        let mut actual = Vec::new();
        if !static_ {
            let receiver = self.receiver_of(fun, t)?;
            actual.push(self.gen_qualifier(receiver)?);
        }
        for &a in args {
            actual.push(self.gen_expr(a)?);
        }
        let this_local = (!static_).then(|| self.locals.fresh(Some(THIS)));
        let def = self.gen_delambdafy_target(m, this_local.clone(), t)?;
        let params = self.with_receiver(def.args, this_local, m, &pos)?;
        let mut stats: Vec<Tree> = params.into_iter().zip(actual).map(|(p, a)| var_def(p, a, &pos)).collect();
        stats.push(def.body.expect("a lambda's body"));
        Ok(Tree::block(stats, pos))
    }

    /// Prepends to `params` the receiver of method `m` as local `this_local`, if given, unless
    /// `m`, of a non-native JS class, has its explicit `this` among them.
    pub fn with_receiver(
        &mut self,
        mut params: Vec<ParamDef>,
        this_local: Option<String>,
        m: SymbolId,
        pos: &Position,
    ) -> Result<Vec<ParamDef>> {
        let owner = self.l.u.symbol(m).owner.expect("a method's class");
        if self.is_non_native_js_class(owner) {
            return Ok(params);
        }
        if let Some(local) = this_local {
            let ptpe = self.class_type(owner)?;
            let name = LocalIdent { name: ir(LocalName::new(local))?, pos: pos.clone() };
            let receiver =
                ParamDef { name, original_name: Some(THIS.into()), ptpe, mutable: false, pos: pos.clone() };
            params.insert(0, receiver);
        }
        Ok(params)
    }

    /// Determines the receiver of a reference `fun` to a method, in `t`.
    pub fn receiver_of(&mut self, fun: TNodeId, t: TNodeId) -> Result<Qualifier> {
        match *self.l.tpd.tree(fun) {
            T::Select { qualifier, .. } => Ok(Qualifier::Tree(qualifier)),
            _ => match self.ident_prefix(fun) {
                Some(q) => Ok(q),
                None => unsupported(self.l.tpd.span(t), "a lambda of a local method on Scala.js"),
            },
        }
    }
}

/// Defines a local as parameter `p`, of value `value`.
pub fn var_def(p: ParamDef, value: Tree, pos: &Position) -> Tree {
    let kind = TreeKind::VarDef {
        name: p.name,
        original_name: p.original_name,
        vtpe: p.ptpe,
        mutable: p.mutable,
        rhs: Box::new(value),
    };
    Tree::new(kind, pos.clone())
}
