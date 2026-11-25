// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! References to objects, fields and locals (dotty's `Select` and `Ident` cases of
//! `genStatOrExpr`, `desugarIdent`, `genAssignableField`).

use super::encode::{NOTHING_CLASS, signature_type_ref};
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{
    ApplyFlags, ClassName, LocalName, MethodIdent, MethodName, Position, SimpleMethodName, Tree, TreeKind,
    Type, TypeRef,
};
use syntax::ast::Span;
use tasty::tags::STATIC;
use tasty::{SymbolId, Type as Ty};
use typer::tpd::TNodeId;

/// The qualifier of a member reference: a tree, or the prefix of an identifier as dotty's
/// `desugarIdent` makes it, without position.
#[derive(Clone, Copy)]
pub enum Qualifier {
    Tree(TNodeId),
    This(SymbolId),
    Module(SymbolId),
}

impl Gen<'_, '_> {
    /// Generates `this` of the current class, or the local standing for it (dotty's `genThis`).
    pub fn gen_this(&mut self, pos: Position) -> Tree {
        let class = self.class.expect("a class");
        let tpe = self.class_type(class).unwrap_or(Type::Any);
        match self.this_local.clone() {
            Some(local) => {
                Tree::new(TreeKind::VarRef { name: LocalName::new(local).expect("a local"), tpe }, pos)
            }
            None if tpe == Type::Any => Tree::new(TreeKind::VarRef { name: LocalName::this(), tpe }, pos),
            None => Tree::new(TreeKind::VarRef { name: LocalName::this(), tpe: tpe.to_non_nullable() }, pos),
        }
    }

    /// Loads object class `c`, or the object of module `c` (dotty's `genLoadModule`).
    pub fn load_module(&mut self, c: SymbolId, pos: Position) -> Result<Tree> {
        let c = match self.l.u.is_module_class(c) {
            true => c,
            false => self.l.u.module_class(c).expect("an object's class"),
        };
        if self.is_js_type(c) {
            return self.load_js_module(c, Span::NONE, pos);
        }
        Ok(Tree::new(TreeKind::LoadModule(self.class_name(c)?), pos))
    }

    /// Refers to local `s` (dotty's `genVarRef`).
    pub fn var_ref(&mut self, s: SymbolId, pos: Position) -> Result<Tree> {
        let name = self.local_name(s)?;
        let erased = self.symbol_erasure(s);
        let tpe = self.ir_type(&erased)?;
        Ok(Tree::new(TreeKind::VarRef { name, tpe }, pos))
    }

    /// Determines the prefix identifier `id` of a member stands for (dotty's
    /// `desugarIdentPrefix`): `this` of a class, or an object, the package object of a member
    /// selected through its package.
    pub fn ident_prefix(&mut self, id: TNodeId) -> Option<Qualifier> {
        let s = self.l.tpd.sym(id)?;
        if !self.l.u.symbol(s).owner.is_some_and(|o| self.l.u.is_class(o)) {
            return None;
        }
        let p = match *self.l.u.ty(self.l.tpd.tpe(id)) {
            Ty::Sym(Some(p), _) | Ty::TermRef(p, _) => p,
            _ => return None,
        };
        if let Some(o) = typer::selected_package_object(self.l.u, p, s) {
            return Some(Qualifier::This(o));
        }
        match *self.l.u.ty(p) {
            Ty::This(c) => self.l.u.class_symbol(c).map(Qualifier::This),
            Ty::Sym(_, m) if self.l.u.is_module(m) => Some(Qualifier::Module(m)),
            _ => None,
        }
    }

    /// Generates qualifier `q`.
    pub fn gen_qualifier(&mut self, q: Qualifier) -> Result<Tree> {
        match q {
            Qualifier::Tree(t) => self.gen_expr(t),
            Qualifier::This(c) if self.l.u.is_module_class(c) && Some(c) != self.class => {
                self.load_module(c, Position::none())
            }
            Qualifier::This(_) => Ok(self.gen_this(Position::none())),
            Qualifier::Module(m) => self.load_module(m, Position::none()),
        }
    }

    /// Generates identifier `id`: a member through its prefix, an object or a local; refuses a
    /// member of another prefix than `this` or an object.
    pub fn gen_ident(&mut self, id: TNodeId) -> Result<Tree> {
        let s = self.l.tpd.sym(id).expect("an identifier's symbol");
        if let Some(q) = self.ident_prefix(id) {
            return self.gen_member(s, q, Position::none());
        }
        let member = self.l.u.symbol(s).owner.is_some_and(|o| self.l.u.is_class(o));
        if member && !self.l.u.is_module(s) {
            return unsupported(self.l.tpd.span(id), "an identifier of a member of a path on Scala.js");
        }
        let pos = self.pos_of(id);
        let typed_prefixed =
            matches!(*self.l.u.ty(self.l.tpd.tpe(id)), Ty::Sym(Some(_), _) | Ty::TermRef(..));
        let in_package =
            self.l.u.symbol(s).owner.is_some_and(|o| self.l.u.symbol(o).kind == tasty::Kind::Package);
        let prefixed = typed_prefixed || in_package;
        let package_object =
            self.l.u.symbol(s).name == names::nme::PACKAGE && self.l.tpd.span(id) != Span::NONE;
        match self.l.u.is_module(s) {
            true if prefixed && !package_object => self.load_module(s, Position::none()),
            true => self.load_module(s, pos),
            false => self.var_ref(s, pos),
        }
    }

    /// Generates selection `t` of `qualifier`; the accessor call of an object of a class is at the
    /// start of `t`.
    pub fn gen_select(&mut self, t: TNodeId, qualifier: TNodeId, pos: Position) -> Result<Tree> {
        let s = self.l.tpd.sym(t).expect("a selection's symbol");
        let pos = match self.l.u.is_module(s) && !self.l.u.is_static_symbol(s) {
            true => self.pos(self.l.tpd.span(t).start_pos()),
            false => pos,
        };
        self.gen_member(s, Qualifier::Tree(qualifier), pos)
    }

    /// Generates member `s` of `q` at `pos`: a static object, the accessor call of an object of a
    /// class, a static field, a field exported at the top level, or a field, one of type
    /// `Nothing` unboxed.
    fn gen_member(&mut self, s: SymbolId, q: Qualifier, pos: Position) -> Result<Tree> {
        if self.l.u.is_module(s) && !self.l.u.is_static_symbol(s) {
            let receiver = self.gen_qualifier(q)?;
            return self.apply_method(receiver, s, Vec::new(), &pos);
        }
        match () {
            _ if self.l.u.is_module(s) => return self.load_module(s, pos),
            _ if self.l.u.symbol(s).flags.has(STATIC) => return self.static_field(s, pos),
            _ if self.is_top_level_exported_field(s) => return self.exported_field_value(s, pos),
            _ => {}
        }
        if self.is_native_member(s) {
            return self.gen_js_native_member_ref(s, &[], (Span::NONE, pos));
        }
        let field = self.field(s, q, pos.clone())?;
        let erased = self.symbol_erasure(s);
        if self.l.u.symbol(s).owner.is_some_and(|o| self.is_non_native_js_class(o)) {
            return self.js_unbox(field, &erased, Span::NONE, pos);
        }
        match self.ir_type(&erased)? {
            Type::Nothing => self.as_instance_of(field, &Type::Nothing, pos),
            _ => Ok(field),
        }
    }

    /// Reads Java static field `f` through its static getter (dotty's `genLoadStaticField`):
    /// `BoxedUnit.UNIT` is `undefined`, `BoxedUnit.TYPE` the class of `void`.
    fn static_field(&mut self, f: SymbolId, pos: Position) -> Result<Tree> {
        let owner = self.l.u.symbol(f).owner.expect("a field's class");
        if self.l.is_boxed_unit_value(f) {
            return Ok(Tree::new(TreeKind::Undefined, pos));
        }
        if self.l.is_boxed_unit_type(f) {
            return Ok(Tree::new(TreeKind::ClassOf(TypeRef::VOID), pos));
        }
        let erased = self.symbol_erasure(f);
        let tpe = self.ir_type(&erased)?;
        let simple = ir(SimpleMethodName::new(self.encoded_name(f)))?;
        let method = ir(MethodName::new(simple, Vec::new(), signature_type_ref(&erased)?))?;
        let method = MethodIdent { name: method, pos: pos.clone() };
        let class_name = self.class_name(owner)?;
        let kind =
            TreeKind::ApplyStatic { flags: ApplyFlags::default(), class_name, method, args: Vec::new(), tpe };
        Ok(Tree::new(kind, pos))
    }

    /// Selects field `f` of `q` (dotty's `genAssignableField`), one of type `Nothing` as of
    /// `Nothing$`, which reads unbox.
    pub fn field(&mut self, f: SymbolId, q: Qualifier, pos: Position) -> Result<Tree> {
        let qualifier = self.gen_qualifier(q)?;
        let owner = self.l.u.symbol(f).owner.expect("a field's class");
        if self.is_non_native_js_class(owner) {
            return self.js_class_field(f, qualifier, pos);
        }
        let erased = self.symbol_erasure(f);
        let tpe = match self.ir_type(&erased)? {
            Type::Nothing => {
                Type::Class { name: ir(ClassName::new(NOTHING_CLASS))?, nullable: true, exact: false }
            }
            t => t,
        };
        let field = self.field_ident(f, &pos)?;
        Ok(Tree::new(TreeKind::Select { qualifier: Box::new(qualifier), field, tpe }, pos))
    }
}
