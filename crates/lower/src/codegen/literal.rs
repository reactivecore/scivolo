// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenExpr.scala
//! Constants and class literals (nscplugin's `genLiteral`).

use super::Gen;
use super::callee::is_primitive;
use crate::{Result, unsupported};
use names::tpnme;
use nir::{GlobalId, Type, TypeId, Val, ValId};
use syntax::ast::constant::Constant;
use typer::tpd::TNodeId;

impl Gen<'_, '_> {
    pub fn gen_literal(&mut self, c: &Constant) -> ValId {
        let v = match *c {
            Constant::Unit => Val::Unit,
            Constant::Null => Val::Null,
            Constant::Boolean(true) => Val::True,
            Constant::Boolean(false) => Val::False,
            Constant::Byte(b) => Val::Byte(b),
            Constant::Short(s) => Val::Short(s),
            Constant::Char(c) => Val::Char(c),
            Constant::Int(i) => Val::Int(i),
            Constant::Long(l) => Val::Long(l),
            Constant::Float(f) => Val::Float(f.to_bits()),
            Constant::Double(d) => Val::Double(d.to_bits()),
            Constant::String(ref units) => Val::String(self.pool.intern_utf16(units)),
        };
        self.val(v)
    }

    /// The runtime class of arrays of `elem` (`Type.toArrayClass`).
    pub fn array_class(&mut self, elem: TypeId) -> GlobalId {
        let simple = primitive_name(self.pool.ty(elem)).unwrap_or(tpnme::OBJECT);
        self.pool.top(&format!("scala.scalanative.runtime.{simple}Array"))
    }

    /// `classOf[tpe]`: the class of an object for its singleton type.
    pub fn gen_class_literal(&mut self, t: TNodeId, tpe: tasty::TypeId) -> Result<ValId> {
        let ty = self.gen_type(tpe);
        if let Type::Array { elem, .. } = *self.pool.ty(ty) {
            let name = self.array_class(elem);
            return Ok(self.val(Val::ClassOf(name)));
        }
        let object = tasty::Erased::object();
        if self.l.u.erase_boxed(tpe) == object {
            let name = self.pool.top("java.lang.Object");
            return Ok(self.val(Val::ClassOf(name)));
        }
        let class = match *self.l.u.ty(tpe) {
            tasty::Type::Sym(_, s) if self.l.u.is_module(s) => self.l.u.module_class(s),
            _ => self.l.u.class_symbol(tpe),
        };
        match class {
            Some(c) if is_primitive(&self.l.u.binary_name(c)) => {
                let simple = self.l.u.symbol(c).name.clone();
                let name = self.pool.top(&format!("scala.scalanative.runtime.Primitive{simple}"));
                Ok(self.val(Val::ClassOf(name)))
            }
            Some(c) => {
                let name = self.type_name(c);
                Ok(self.val(Val::ClassOf(name)))
            }
            _ => unsupported(self.l.tpd.span(t), "classOf of a type that is not a class"),
        }
    }
}

/// The Scala name of primitive type `t`, `Unit` left out.
pub fn primitive_name(t: &Type) -> Option<&'static str> {
    Some(match t {
        Type::Bool => tpnme::BOOLEAN,
        Type::Char => tpnme::CHAR,
        Type::Byte => tpnme::BYTE,
        Type::Short => tpnme::SHORT,
        Type::Int => tpnme::INT,
        Type::Long => tpnme::LONG,
        Type::Float => tpnme::FLOAT,
        Type::Double => tpnme::DOUBLE,
        _ => return None,
    })
}
