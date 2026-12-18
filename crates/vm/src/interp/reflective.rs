//! `dynmethod`: calls through structural types, via proxies like the ones Scala Native's linker
//! generates, which take and return boxed values.

use super::{Flow, Func, FuncId, func_ref};
use crate::class::ClassId;
use crate::{Gap, LoadError, Vm, World};
use nir::{DefnKind, GlobalId, StrId, Type, TypeId, demangle};
use std::rc::Rc;

/// The target of a proxy and its parameter and result types, receiver first.
pub struct Proxy {
    pub target: FuncId,
    pub params: Box<[TypeId]>,
    pub ret: TypeId,
}

/// Finds the method a structural call of proxy signature `wanted` calls on the class whose
/// lookup order (by name, itself first) is `order`: the first public method defined there whose
/// proxy signature is `wanted`.
pub fn proxied(world: &mut World, order: &[GlobalId], wanted: &str) -> Result<Option<GlobalId>, LoadError> {
    for &owner in order {
        for m in world.members(owner)?.to_vec() {
            let proxy = proxy_signature(world.pool.member_sig(m).unwrap_or_default());
            if proxy.as_deref() == Some(wanted) && matches!(world.defn(m)?.kind, DefnKind::Define { .. }) {
                return Ok(Some(m));
            }
        }
    }
    Ok(None)
}

/// Determines the proxy signature by which a structural call reaches member `sig`: that of a
/// public method, none for another member.
pub fn proxy_signature(sig: &str) -> Option<String> {
    sig.ends_with('O').then(|| demangle::to_proxy(sig)).flatten()
}

/// Names the class of the `BoxedUnit` instance, which a proxy of a `Unit` method returns.
pub const BOXED_UNIT: &str = "scala.runtime.BoxedUnit";

/// Names the class that boxes values of primitive type `ty` where a proxy takes or returns an
/// object.
pub fn box_class(ty: &Type) -> Option<&'static str> {
    Some(match ty {
        Type::Bool => "java.lang.Boolean",
        Type::Char => "java.lang.Character",
        Type::Byte => "java.lang.Byte",
        Type::Short => "java.lang.Short",
        Type::Int => "java.lang.Integer",
        Type::Long => "java.lang.Long",
        Type::Float => "java.lang.Float",
        Type::Double => "java.lang.Double",
        Type::Size => "scala.scalanative.unsafe.Size",
        Type::Ptr => "scala.scalanative.unsafe.Ptr",
        _ => return None,
    })
}

impl Vm {
    /// A function reference to the proxy of method `proxy` for the class of `obj`.
    pub fn dyn_method(&mut self, obj: usize, proxy: StrId) -> Flow {
        if obj == 0 {
            return self.null_pointer();
        }
        let cls = self.class_of(obj);
        if let Some(&f) = self.funcs.proxies.get(&(cls, proxy)) {
            return Ok(func_ref(f));
        }
        let wanted = self.world.pool.str(proxy).to_owned();
        let Some(target) = self.find_proxied(cls, &wanted)? else {
            let what = format!("{}::{}", self.class_name(cls), demangle::sig(&wanted));
            return self.throw_new_with("java.lang.NoSuchMethodException", &what);
        };
        let defn = self.world.defn(target)?;
        let DefnKind::Define { ty, .. } = defn.kind else { unreachable!("found among defines") };
        let Type::Function(params, ret) = self.world.pool.ty(ty).clone() else {
            return Err(self.gap(Gap::MethodWithoutFunctionType).into());
        };
        let proxy_fn = Proxy { target: self.func(target)?, params: params.into(), ret };
        let id = self.funcs.all.len() as FuncId;
        self.funcs.all.push(Func::Proxy { name: target, proxy: Rc::new(proxy_fn) });
        self.funcs.proxies.insert((cls, proxy), id);
        Ok(func_ref(id))
    }

    /// The public method of `cls`, in its lookup order, whose proxy signature is `wanted`.
    fn find_proxied(&mut self, cls: ClassId, wanted: &str) -> Flow<Option<GlobalId>> {
        let order: Vec<GlobalId> = self.lookup_order(cls).into_iter().map(|a| self.class(a).name).collect();
        Ok(proxied(&mut self.world, &order, wanted)?)
    }

    /// Runs the static initializers that register classes with `scala.scalanative.reflect.Reflect`,
    /// which Scala Native runs at startup: those of every class with a generated
    /// `…$scalanative$ReflectivelyInstantiate$` companion, but for classes that cannot be loaded.
    pub fn register_reflective_classes(&mut self) -> Flow<()> {
        const SUFFIX: &str = "$scalanative$ReflectivelyInstantiate$";
        for companion in self.world.tops_ending(SUFFIX) {
            let owner = self.world.top(companion.strip_suffix(SUFFIX).unwrap_or(&companion));
            if self.loadable(owner) {
                self.link(owner)?;
            }
        }
        Ok(())
    }

    /// Calls `proxy` with boxed `args`: unboxes them, calls the target and boxes its result.
    pub fn call_proxy(&mut self, proxy: &Proxy, args: &[u64]) -> Flow {
        let mut values = Vec::with_capacity(args.len());
        for (i, &a) in args.iter().enumerate() {
            let ty = proxy.params.get(i).copied();
            values.push(match ty {
                Some(ty) if i > 0 => self.boxing_of(ty, a, false)?,
                _ => a,
            });
        }
        let result = self.call(proxy.target, &values)?;
        match self.world.pool.ty(proxy.ret) {
            Type::Unit => Ok(self.unit()? as u64),
            _ => self.boxing_of(proxy.ret, result, true),
        }
    }

    /// Boxes (or unboxes) `v` if `ty` is a primitive type, else returns it unchanged.
    pub fn boxing_of(&mut self, ty: TypeId, v: u64, boxing: bool) -> Flow {
        let Some(class) = box_class(self.world.pool.ty(ty)) else { return Ok(v) };
        let name = self.world.top(class);
        let boxed = TypeId(self.world.pool.types.intern(Type::Ref { name, exact: false, nullable: true }));
        let cells: [std::cell::Cell<u64>; 4] = Default::default();
        self.boxed(boxed, boxing, v, &cells)
    }
}
