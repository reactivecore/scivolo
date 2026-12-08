//! Java classes of the Scala library without TASTy, entered with their parents and members:
//! `scala.math.ScalaNumber`, and `scala.runtime`'s.

use super::any_members::{class_type, method};
use super::builtin::synthetic;
use super::defn::PrimitiveClass;
use super::{Kind, SymbolId, Universe};
use crate::tags::{ABSTRACT, PROTECTED};
use crate::types::Type;
use names::nme;

pub fn enter(u: &mut Universe, object: SymbolId) {
    super::runtime_stubs::enter(u, object);
    let Some(math) = u.package("scala.math") else { return };
    if u.pending.get(&math).is_some_and(|f| f.iter().any(|(stem, _)| stem == "ScalaNumber")) {
        return;
    }
    let number = synthetic(u, math, "ScalaNumber", Kind::Class, &[ABSTRACT]);
    u.loaders.java_stubs.insert(number);
    let parent = class_type(u, "java.lang", "Number");
    u.parents.insert(number, vec![parent]);
    let boolean = class_type(u, "scala", PrimitiveClass::BOOLEAN.name);
    let object = u.types.intern(Type::Sym(None, object));
    let this = u.types.intern(Type::Sym(None, number));
    method(u, number, nme::CONSTRUCTOR, &[], this, &[]);
    method(u, number, "isWhole", &[], boolean, &[PROTECTED]);
    method(u, number, "underlying", &[], object, &[]);
}
