// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The JS constructor of a non-native JS class (dotty's `genJSClassCapturesAndConstructor`,
//! `genJSClassCtorDispatch`).

use super::js_ctor_parts::PrimaryParts;
use super::js_ctor_tree::{Chosen, CtorNode};
use super::js_dispatch::Exported;
use super::js_overloads::Overload;
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{
    JsConstructorBody, JsConstructorDef, LocalIdent, LocalName, MemberFlags, MemberNamespace, OptimizerHints,
    ParamDef, Position, Tree, TreeKind, Type, Utf16String, Version,
};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree as T};

/// The base of the local holding the number of the chosen constructor.
const OVERLOAD: &str = "overload";

impl Gen<'_, '_> {
    /// Generates the one JS constructor at `pos` of the current class from its primary
    /// constructor `primary` and its secondary constructors `secondaries` (dotty's
    /// `genJSClassCapturesAndConstructor` of a static class): the parameters of all as locals,
    /// the number of the one the JS arguments choose, the secondary constructors' statements
    /// before their calls, the primary's before the super constructor call but its field
    /// initializers, the call, the others, then the secondary constructors' after their calls.
    /// Its class captures, of a nested class, are its super class (`super_param`) and the outer
    /// instances its constructors take; `this` is the local of an anonymous class's instance.
    pub fn gen_js_constructor(
        &mut self,
        (primary, secondaries): (TNodeId, &[TNodeId]),
        super_param: Option<&str>,
        pos: &Position,
    ) -> Result<(JsConstructorDef, Vec<ParamDef>)> {
        let ctor = self.l.tpd.sym(primary).expect("a constructor's symbol");
        let outer = std::mem::take(&mut self.locals);
        let outer_method = self.method.replace(ctor);
        let outer_initialized = std::mem::replace(&mut self.module_initialized, false);
        let outer_captures = std::mem::take(&mut self.js_class_captures);
        let outer_this = std::mem::replace(&mut self.this_local, self.anon_self.clone());
        if let Some(name) = super_param {
            self.locals.fresh(Some(name));
        }
        let out = self.gen_js_constructor_in_scope((primary, secondaries), pos);
        self.this_local = outer_this;
        let captures = std::mem::replace(&mut self.js_class_captures, outer_captures);
        self.locals = outer;
        self.method = outer_method;
        self.module_initialized = outer_initialized;
        Ok((out?, captures.into_iter().map(|(_, p)| p).collect()))
    }

    fn gen_js_constructor_in_scope(
        &mut self,
        (primary, secondary_defs): (TNodeId, &[TNodeId]),
        pos: &Position,
    ) -> Result<JsConstructorDef> {
        let ctor = self.l.tpd.sym(primary).expect("a constructor's symbol");
        let T::DefDef { rhs: Some(rhs), .. } = *self.l.tpd.tree(primary) else {
            unreachable!("a constructor")
        };
        let mut parts = PrimaryParts::default();
        self.split_primary(rhs, &mut parts)?;
        let Some(super_call) = parts.super_call else {
            return unsupported(self.l.tpd.span(primary), "a JS constructor without super constructor call");
        };
        if self.l.u.is_static_module(self.class.expect("a class")) {
            parts.after.insert(0, Tree::new(TreeKind::StoreModule, super_call.pos.clone()));
        }
        let mut secondaries = Vec::new();
        for &dd in secondary_defs {
            let outer = self.method.replace(self.l.tpd.sym(dd).expect("a constructor's symbol"));
            let split = self.split_secondary(dd);
            self.method = outer;
            secondaries.push(split?);
        }

        let mut before = Vec::new();
        let defs = std::iter::once(primary).chain(secondary_defs.iter().copied()).collect::<Vec<_>>();
        for &dd in &defs {
            let params = self.term_params(dd);
            let rhs = match *self.l.tpd.tree(dd) {
                T::DefDef { rhs, .. } => rhs,
                _ => None,
            };
            let own = params
                .iter()
                .copied()
                .filter(|&p| self.l.tpd.sym(p).is_some_and(|s| !self.is_capture_param(s)));
            let anonymous = self.l.is_anonymous_class(self.class.expect("a class"));
            let rhs = rhs.filter(|_| !anonymous);
            let start = |s: Span| Span::new(s.start(), s.end(), s.start());
            let ctor_at = if dd == primary { start(self.l.tpd.span(dd)) } else { self.l.tpd.span(dd) };
            let next = own.chain(rhs).map(|t| self.l.tpd.span(t)).find(|s| s.exists());
            let first_at = next.map(start).or(anonymous.then_some(ctor_at));
            for p in params {
                let s = self.l.tpd.sym(p).expect("a parameter's symbol");
                let at = match self.l.tpd.span(p) {
                    _ if self.l.is_captured_param(s) => ctor_at,
                    at if at.exists() => at,
                    _ => first_at.unwrap_or(Span::NONE),
                };
                let name = self.local_ident(s, pos)?;
                let original_name = self.original_local_name(s);
                let erased = self.symbol_erasure(s);
                let vtpe = self.ir_type(&erased)?;
                let rhs = Box::new(zero_of(&vtpe, pos));
                let def = TreeKind::VarDef { name, original_name, vtpe, mutable: true, rhs };
                before.push(Tree::new(def, self.pos(at)));
            }
        }

        let tree = CtorNode::of(ctor, &secondaries);
        let mut order = Vec::new();
        tree.preorder(&mut order);
        let mut alts = Vec::new();
        for (index, num) in order {
            let dd = index.map_or(primary, |i| secondary_defs[i]);
            let sym = self.l.tpd.sym(dd).expect("a constructor's symbol");
            let params: Vec<SymbolId> =
                self.term_params(dd).into_iter().map(|p| self.l.tpd.sym(p).expect("a parameter")).collect();
            let mut captured = Vec::new();
            for &p in &params {
                captured.push(self.is_capture_param(p));
                if self.is_capture_param(p) {
                    let at = self.pos_of(dd);
                    let capture = self.capture_param(p, &at)?;
                    self.js_class_captures.push((p, capture));
                }
            }
            let exported = Exported::of_kept(self, sym, &captured)?;
            alts.push(Overload {
                exported,
                pos: self.pos_of(dd),
                at: self.l.tpd.span(dd),
                ctor: Some((params, num)),
            });
        }
        let refs: Vec<&Exported> = alts.iter().map(|o| &o.exported).collect();
        let (args, rest_param, registry) = self.formal_args(&refs, pos)?;
        let dispatch = match alts.as_slice() {
            [only] => self.gen_ctor_dispatch_body(only, &registry)?,
            _ => self.gen_overloads(&alts, &registry, pos)?,
        };
        let overload = ir(LocalName::new(self.locals.fresh(Some(OVERLOAD))))?;
        let name = LocalIdent { name: overload.clone(), pos: pos.clone() };
        let rhs = Box::new(dispatch);
        let def = TreeKind::VarDef { name, original_name: None, vtpe: Type::Int, mutable: false, rhs };
        before.push(Tree::new(def, pos.clone()));

        let chosen = Chosen { overload: &overload, pos };
        let primary_params: Vec<_> = alts[0].ctor.clone().expect("constructor parameters").0;
        for node in &tree.children {
            before.push(self.ctor_pre_stats(node, (&primary_params, &secondaries), &chosen)?);
        }
        before.extend(parts.before);
        for node in &tree.children {
            parts.after.push(self.ctor_post_stats(node, &secondaries, &chosen));
        }
        parts.after.push(Tree::new(TreeKind::Undefined, pos.clone()));
        let body = JsConstructorBody {
            before_super: before,
            super_call,
            after_super: parts.after,
            pos: self.pos_of(primary),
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
}

/// Builds the zero of IR type `tpe` (Scala.js's `zeroOf`).
pub fn zero_of(tpe: &Type, pos: &Position) -> Tree {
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
