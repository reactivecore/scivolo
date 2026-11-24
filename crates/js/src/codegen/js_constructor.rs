// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The JS constructor of a non-native JS class (dotty's `genJSClassCapturesAndConstructor`,
//! `genPrimaryJSClassCtor`, `genJSClassCtorDispatch`).

use super::js_dispatch::Exported;
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{
    JsConstructorBody, JsConstructorDef, LocalIdent, LocalName, MemberFlags, MemberNamespace, OptimizerHints,
    Position, Tree, TreeKind, Type, Utf16String, Version,
};
use syntax::ast::Span;
use typer::tpd::{TNodeId, Tree as T};

/// The base of the local holding the number of the chosen constructor.
const OVERLOAD: &str = "overload";

/// The statements of a primary JS constructor around its super constructor call.
#[derive(Default)]
struct CtorParts {
    before: Vec<Tree>,
    super_call: Option<Tree>,
    after: Vec<Tree>,
}

impl Gen<'_, '_> {
    /// Generates the JS constructor of the current class from its primary constructor `dd`
    /// (dotty's `genJSClassCapturesAndConstructor` of one constructor) at `pos`: its parameters as
    /// locals assigned from the JS arguments, the constructor's statements before the super
    /// constructor call but the field initializers, the call, then the others.
    pub fn gen_js_constructor(&mut self, dd: TNodeId, pos: &Position) -> Result<JsConstructorDef> {
        let ctor = self.l.tpd.sym(dd).expect("a constructor's symbol");
        let outer = std::mem::take(&mut self.locals);
        let outer_method = self.method.replace(ctor);
        let outer_initialized = std::mem::replace(&mut self.module_initialized, false);
        let out = self.gen_js_constructor_in_scope(dd, pos);
        self.locals = outer;
        self.method = outer_method;
        self.module_initialized = outer_initialized;
        out
    }

    fn gen_js_constructor_in_scope(&mut self, dd: TNodeId, pos: &Position) -> Result<JsConstructorDef> {
        let ctor = self.l.tpd.sym(dd).expect("a constructor's symbol");
        let T::DefDef { rhs: Some(rhs), .. } = *self.l.tpd.tree(dd) else { unreachable!("a constructor") };
        let mut parts = CtorParts::default();
        self.split_ctor(rhs, &mut parts)?;
        let Some(super_call) = parts.super_call else {
            return unsupported(self.l.tpd.span(dd), "a JS constructor without super constructor call");
        };
        if self.l.u.is_static_module(self.class.expect("a class")) {
            parts.after.insert(0, Tree::new(TreeKind::StoreModule, super_call.pos.clone()));
        }

        let params = self.term_params(dd);
        let mut before = Vec::new();
        for &p in &params {
            let s = self.l.tpd.sym(p).expect("a parameter's symbol");
            let name = self.local_ident(s, pos)?;
            let original_name = self.original_local_name(s);
            let erased = self.symbol_erasure(s);
            let vtpe = self.ir_type(&erased)?;
            let rhs = Box::new(zero_of(&vtpe, pos));
            let def = TreeKind::VarDef { name, original_name, vtpe, mutable: true, rhs };
            before.push(Tree::new(def, self.pos_of(p)));
        }

        let exported = Exported::of(self, ctor)?;
        let (args, rest_param, registry) = self.formal_args(&exported, pos)?;
        let cpos = self.pos_of(dd);
        let mut assigns = Vec::new();
        let mut prev = Vec::new();
        for (i, &p) in params.iter().enumerate() {
            let s = self.l.tpd.sym(p).expect("a parameter's symbol");
            let rhs = self.gen_scala_arg((&exported, i), &registry, &prev, &cpos)?;
            let lhs = self.var_ref(s, cpos.clone())?;
            prev.push(lhs.clone());
            assigns
                .push(Tree::new(TreeKind::Assign { lhs: Box::new(lhs), rhs: Box::new(rhs) }, cpos.clone()));
        }
        assigns.push(Tree::new(TreeKind::IntLiteral(0), cpos.clone()));
        let overload = ir(LocalName::new(self.locals.fresh(Some(OVERLOAD))))?;
        let rhs = Box::new(Tree::block(assigns, cpos));
        let name = LocalIdent { name: overload, pos: pos.clone() };
        let def = TreeKind::VarDef { name, original_name: None, vtpe: Type::Int, mutable: false, rhs };
        before.push(Tree::new(def, pos.clone()));
        before.extend(parts.before);
        parts.after.push(Tree::new(TreeKind::Undefined, pos.clone()));

        let body = JsConstructorBody {
            before_super: before,
            super_call,
            after_super: parts.after,
            pos: self.pos_of(dd),
        };
        Ok(JsConstructorDef {
            flags: MemberFlags::default().with_namespace(MemberNamespace::Constructor),
            args,
            rest_param,
            body,
            optimizer_hints: OptimizerHints::default(),
            version: Version::Unversioned,
            pos: pos.clone(),
        })
    }

    /// Splits constructor body `t` into `parts` (dotty's `genPrimaryJSClassCtor`): the super
    /// constructor call; after it, the statements following it and the assignments of a
    /// parameter to a field of `this`; the others before.
    fn split_ctor(&mut self, t: TNodeId, parts: &mut CtorParts) -> Result<()> {
        match *self.l.tpd.tree(t) {
            T::Block { stats, expr } => {
                let stats = self.l.tpd.items(stats).to_vec();
                for &s in &stats {
                    self.split_ctor(s, parts)?;
                }
                if self.l.tpd.span(expr) == self.l.tpd.span(t)
                    && let (T::Literal { .. }, Some(&last)) = (self.l.tpd.tree(expr), stats.last())
                {
                    let at = self.pos(Span::at(self.l.tpd.span(last).end()));
                    let skip = Tree::new(TreeKind::Skip, at);
                    match parts.super_call {
                        Some(_) => parts.after.push(skip),
                        None => parts.before.push(skip),
                    }
                    return Ok(());
                }
                return self.split_ctor(expr, parts);
            }
            T::Apply { fun, args } if self.is_super_constructor(fun) => {
                let m = self.l.tpd.sym(fun).expect("a constructor");
                let args = self.l.tpd.items(args).to_vec();
                let args = self.gen_js_args(m, &args)?;
                let call = Tree::new(TreeKind::JsSuperConstructorCall(args), self.pos_of(t));
                parts.super_call = Some(call);
                return Ok(());
            }
            _ => {}
        }
        let field_init = match *self.l.tpd.tree(t) {
            T::Assign { lhs, rhs } => {
                matches!(self.l.tpd.tree(rhs), T::Ident { .. }) && self.is_this_field(lhs)
            }
            _ => false,
        };
        let stat = self.gen_stat(t)?;
        match parts.super_call.is_some() || field_init {
            true => parts.after.push(stat),
            false => parts.before.push(stat),
        }
        Ok(())
    }

    /// Tells whether `fun` is the constructor of a super class selected on `super`.
    fn is_super_constructor(&self, fun: TNodeId) -> bool {
        let T::Select { qualifier, .. } = *self.l.tpd.tree(fun) else { return false };
        matches!(self.l.tpd.tree(qualifier), T::Super { .. })
            && self.l.tpd.sym(fun).is_some_and(|m| self.is_class_constructor(m))
    }

    /// Tells whether `lhs` is a field of `this` (dotty's `isThisField`).
    fn is_this_field(&mut self, lhs: TNodeId) -> bool {
        match *self.l.tpd.tree(lhs) {
            T::Select { qualifier, .. } => {
                matches!(*self.l.tpd.tree(qualifier), T::This { .. })
                    && self.l.tpd.sym(qualifier) == self.class
            }
            T::Ident { .. } => {
                matches!(self.ident_prefix(lhs), Some(super::refs::Qualifier::This(c)) if Some(c) == self.class)
            }
            _ => false,
        }
    }
}

/// Builds the zero of IR type `tpe` (Scala.js's `zeroOf`).
fn zero_of(tpe: &Type, pos: &Position) -> Tree {
    let kind = match tpe {
        Type::Boolean => TreeKind::BooleanLiteral(false),
        Type::Char => TreeKind::CharLiteral(0),
        Type::Byte => TreeKind::ByteLiteral(0),
        Type::Short => TreeKind::ShortLiteral(0),
        Type::Int => TreeKind::IntLiteral(0),
        Type::Long => TreeKind::LongLiteral(0),
        Type::Float => TreeKind::FloatLiteral(0.0),
        Type::Double => TreeKind::DoubleLiteral(0.0),
        Type::String => TreeKind::StringLiteral(Utf16String::from("")),
        Type::Undef => TreeKind::Undefined,
        _ => TreeKind::Null,
    };
    Tree::new(kind, pos.clone())
}
