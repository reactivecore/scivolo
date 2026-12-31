// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CapturedVars.scala
//! The classes `scala.runtime.XRef` holding captured variables, defined if the library has no
//! TASTy for them.

use super::{java_class, java_static, member, package, type_ref};
use names::{nme, tpnme};
use tasty::tags::MUTABLE;
use tasty::{Erased, Flags, Kind, SymbolId, TypeId, Universe};

/// The class holding a captured variable, its field `elem` and its static method `create`.
#[derive(Clone, Copy)]
pub struct Ref {
    pub class: SymbolId,
    pub elem: SymbolId,
    pub create: SymbolId,
}

/// The class holding a captured variable of erased type `e` (dotty's `refClass`): `IntRef` for
/// `Int` and so on, `ObjectRef` for references.
pub fn ref_class(u: &mut Universe, e: &Erased) -> Result<Ref, String> {
    let prim = e.primitive_class();
    let runtime = package(u, "scala.runtime")?;
    let class = java_class(u, runtime, &format!("{}Ref", prim.map_or(tpnme::OBJECT, |p| p.name)));
    let elem_type: TypeId = match prim {
        None => type_ref(u, u.defn().object),
        Some(p) => {
            let c = member(u, u.defn().scala, p.name, Kind::Class)?;
            type_ref(u, c)
        }
    };
    let elem = match member(u, class, nme::ELEM, Kind::Val) {
        Ok(f) => f,
        Err(_) => {
            let f = u.define(super::symbol(nme::ELEM, Kind::Val, class, Flags::default().with(MUTABLE)));
            u.set_info(f, elem_type);
            f
        }
    };
    let ref_type = type_ref(u, class);
    let binder = u.fresh_binder();
    let params = [(u.intern_name(nme::ELEM), elem_type)];
    let info = u.intern_method(binder, &params, ref_type, false, false);
    let create = java_static(u, class, nme::CREATE, Kind::Def, info);
    Ok(Ref { class, elem, create })
}
