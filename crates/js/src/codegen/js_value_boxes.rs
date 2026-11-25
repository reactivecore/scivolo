// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Values of value classes exchanged with JS, as instances of their classes (dotty's `box` and
//! `unbox` of an `ErasedValueType`, `genExposedFieldIRType`).

use super::Gen;
use lower::Result;
use names::nme;
use sjsir::{Position, Tree, TreeKind, Type};
use tasty::{Erased, Kind, SymbolId};

impl Gen<'_, '_> {
    /// Boxes `body` of erased type `tpe` to a JS value (dotty's `box`): a value class's value as a
    /// new instance of its class, a unit followed by `undefined`.
    pub fn js_boxed(&mut self, body: Tree, tpe: &Erased, pos: &Position) -> Result<Tree> {
        let Erased::Value(name, _) = tpe else { return Ok(super::boxes::boxed(body, tpe, pos)) };
        let class = self.value_class(name);
        let ctor = self.l.u.decls_named(class, nme::CONSTRUCTOR)[0];
        let (class_name, ctor) = (self.class_name(class)?, self.method_ident(ctor, pos)?);
        Ok(Tree::new(TreeKind::New { class_name, ctor, args: vec![body] }, pos.clone()))
    }

    /// Unboxes `value`, a JS value, to the value of value class `name` (dotty's `unbox` of an
    /// `ErasedValueType`): its underlying value of it cast to the class.
    pub fn js_unbox_value(&mut self, value: Tree, name: &str, pos: &Position) -> Result<Tree> {
        let class = self.value_class(name);
        let tpe = self.value_class_type(name)?;
        let cast = Tree::new(TreeKind::AsInstanceOf { expr: Box::new(value), tpe }, pos.clone());
        let param = self.l.u.underlying(class).expect("a value class's underlying value");
        let param_name = self.l.u.symbol(param).name.clone();
        let getters = self.l.u.decls_named(class, &param_name);
        let getter = getters.into_iter().find(|&g| self.l.u.symbol(g).kind != Kind::Param).unwrap_or(param);
        self.apply_method(cast, getter, Vec::new(), pos)
    }

    /// Erases the parameter and result types of method `m` as JS sees them (dotty's types of
    /// `elimErasedValueType`): a value class's as its value.
    pub fn js_erased_method(&mut self, m: SymbolId) -> (Vec<Erased>, Erased) {
        let (params, result) = self.l.u.erased_method(m);
        let (value_params, value_result) = self.l.u.erased_method_value(m);
        let pick = |e: Erased, v: Erased| if let Erased::Value(..) = v { v } else { e };
        let params = params.into_iter().zip(value_params).map(|(e, v)| pick(e, v)).collect();
        (params, pick(result, value_result))
    }

    /// Erases the type of field `f` as JS sees it (dotty's type of a field in
    /// `elimErasedValueType`): a value class's as its underlying value.
    pub fn field_erasure(&mut self, f: SymbolId) -> Erased {
        match self.symbol_erasure(f) {
            Erased::Value(_, underlying) => *underlying,
            e => e,
        }
    }

    /// The IR type of the instances of value class `name`.
    pub fn value_class_type(&mut self, name: &str) -> Result<Type> {
        let class = self.value_class(name);
        Ok(Type::Class { name: self.class_name(class)?, nullable: true, exact: false })
    }

    fn value_class(&mut self, name: &str) -> SymbolId {
        self.l.u.class_of_binary_name(name).expect("a value class")
    }
}
