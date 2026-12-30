use super::{java_class, java_static, member, package, type_ref};
use names::tpnme;
use names::{name_kinds, nme};
use tasty::{Kind, SymbolId, TypeId, Universe};

/// What `==` on references and `##` call, and the classes whose instances may be boxed values.
#[derive(Clone, Copy)]
pub struct Equality {
    pub any_equals: SymbolId,
    pub boxes_runtime: SymbolId,
    /// `BoxesRunTime.equals(Object, Object)`, a Java static method.
    pub equals: SymbolId,
    pub statics: SymbolId,
    /// `Statics.anyHash(Object)` and `Statics.releaseFence()`, Java static methods.
    pub any_hash: SymbolId,
    pub release_fence: SymbolId,
    pub number: SymbolId,
    pub character: SymbolId,
    pub boolean: SymbolId,
    pub serializable: SymbolId,
    pub comparable: SymbolId,
}

impl Equality {
    /// Looks up the definitions, defining the Java statics the library has no TASTy for.
    pub fn new(u: &mut Universe) -> Result<Equality, String> {
        let defn = u.defn();
        let (scala, java_lang, any) = (defn.scala, defn.java_lang, defn.any);
        let runtime = package(u, "scala.runtime")?;
        let java_io = package(u, "java.io")?;
        let object = type_ref(u, defn.object);
        let boolean = member(u, scala, tpnme::BOOLEAN, Kind::Class)?;
        let boolean = type_ref(u, boolean);
        let int = member(u, scala, tpnme::INT, Kind::Class)?;
        let int = type_ref(u, int);
        let boxes_runtime = java_class(u, runtime, "BoxesRunTime");
        let info = method(u, &[object, object], boolean);
        let equals = java_static(u, boxes_runtime, nme::EQUALS, Kind::Def, info);
        let statics = java_class(u, runtime, "Statics");
        let info = method(u, &[object], int);
        let any_hash = java_static(u, statics, nme::ANY_HASH, Kind::Def, info);
        let unit = type_ref(u, defn.unit);
        let info = method(u, &[], unit);
        let release_fence = java_static(u, statics, nme::RELEASE_FENCE, Kind::Def, info);
        Ok(Equality {
            any_equals: member(u, any, nme::EQUALS, Kind::Def)?,
            boxes_runtime,
            equals,
            statics,
            any_hash,
            release_fence,
            number: member(u, java_lang, "Number", Kind::Class)?,
            character: member(u, java_lang, "Character", Kind::Class)?,
            boolean: member(u, java_lang, tpnme::BOOLEAN, Kind::Class)?,
            serializable: member(u, java_io, tpnme::SERIALIZABLE, Kind::Class)?,
            comparable: member(u, java_lang, tpnme::COMPARABLE, Kind::Class)?,
        })
    }
}

/// The type of a method taking `params` named `x$0`… and returning `result`.
pub fn method(u: &mut Universe, params: &[TypeId], result: TypeId) -> TypeId {
    let binder = u.fresh_binder();
    let params: Vec<_> = params
        .iter()
        .enumerate()
        .map(|(i, &t)| (u.intern_name(&name_kinds::synthetic_param(i)), t))
        .collect();
    u.intern_method(binder, &params, result, false, false)
}
