// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/GenerateReflectiveProxies.scala
//! Reflective proxies, which structural calls (`dynmethod`) call: a method's boxed arguments
//! unboxed, a virtual call of the method, its result boxed.

use crate::R;
use nir::{Body, Defn, DefnKind, GlobalId, Inst, Local, Next, Op, Param, StrId, Type, TypeId, Val, ValId};
use vm::World;

/// Whether `sig` is a proxy signature, which a `dynmethod` names.
pub fn is_proxy(sig: &str) -> bool {
    sig.starts_with('P')
}

/// Finds the proxy a structural call of proxy signature `sig` calls on the class whose lookup
/// order (by name, itself first) is `order`, defining it in `world` on first use; none if the
/// class has no public method of that signature (`vm::proxied`).
pub fn proxy(world: &mut World, order: &[GlobalId], sig: StrId) -> R<Option<GlobalId>> {
    let wanted = world.pool.str(sig).to_owned();
    let Some(target) = vm::proxied(world, order, &wanted).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let name = world.member(world.owner(target), &wanted);
    if world.defn(name).is_err() {
        let defn = proxy_defn(world, name, target)?;
        world.define(defn);
    }
    Ok(Some(name))
}

/// Builds proxy `name` of method `target` (`genReflProxy`).
fn proxy_defn(world: &mut World, name: GlobalId, target: GlobalId) -> R<Defn> {
    let defn = world.defn(target).map_err(|e| e.to_string())?;
    let DefnKind::Define { ty: target_ty, .. } = defn.kind else { return Err("a proxy of no method".into()) };
    let Type::Function(params, ret) = world.pool.ty(target_ty).clone() else {
        return Err("a proxy of a method without a function type".into());
    };
    let proxy_params: Vec<Param> = params
        .iter()
        .enumerate()
        .map(|(i, &ty)| Param { id: Local(i as u64 + 1), ty: if i == 0 { ty } else { boxed(world, ty) } })
        .collect();
    let mut e = Emit { insts: vec![Inst::Label(Local(0), proxy_params.clone())], next: params.len() as u64 };

    let mut args = Vec::with_capacity(params.len());
    for (p, &ty) in proxy_params.iter().zip(&params) {
        let v = val(world, Val::Local(p.id, p.ty));
        args.push(match p.ty == ty {
            true => v,
            false => e.assign(world, Op::Unbox { ty: p.ty, obj: v }, ty),
        });
    }

    let ptr_ty = intern(world, Type::Ptr);
    let sig = world.pool.member_sig(target).unwrap_or_default().to_owned();
    let sig = StrId(world.pool.strings.intern_str(&sig));
    let ptr = e.assign(world, Op::Method { obj: args[0], sig }, ptr_ty);
    let result = e.assign(world, Op::Call { ty: target_ty, ptr, args }, ret);
    let ret_ty = e.ret(world, result, ret);

    let ty = intern(world, Type::Function(proxy_params.iter().map(|p| p.ty).collect(), ret_ty));
    let positions = vec![defn.pos; e.insts.len()];
    let body = Body { positions, insts: e.insts, local_names: Vec::new(), scopes: Vec::new() };
    Ok(Defn { name, attrs: vec![nir::Attr::Dyn], pos: defn.pos, kind: DefnKind::Define { ty, body } })
}

/// The instructions of a proxy body and its last local.
struct Emit {
    insts: Vec<Inst>,
    next: u64,
}

impl Emit {
    /// Appends `op`, whose result has type `ty`, and returns its result.
    fn assign(&mut self, world: &mut World, op: Op, ty: TypeId) -> ValId {
        self.next += 1;
        let id = Local(self.next);
        self.insts.push(Inst::Let { id, op, unwind: Next::None, scope: 0 });
        val(world, Val::Local(id, ty))
    }

    /// Returns `result` of type `ret` as an object: `unit` as `BoxedUnit`, a primitive boxed;
    /// the proxy's result type.
    fn ret(&mut self, world: &mut World, result: ValId, ret: TypeId) -> TypeId {
        if matches!(world.pool.ty(ret), Type::Unit) {
            let unit = val(world, Val::Unit);
            self.insts.push(Inst::Ret(unit));
            return class_type(world, "scala.scalanative.runtime.BoxedUnit");
        }
        let boxed_ty = boxed(world, ret);
        let out = match boxed_ty == ret {
            true => result,
            false => self.assign(world, Op::Box { ty: boxed_ty, obj: result }, boxed_ty),
        };
        self.insts.push(Inst::Ret(out));
        class_type(world, "java.lang.Object")
    }
}

/// The type of `ty`'s values in a proxy: its box class if it is primitive, else `ty`.
fn boxed(world: &mut World, ty: TypeId) -> TypeId {
    match vm::box_class(world.pool.ty(ty)) {
        Some(class) => class_type(world, class),
        None => ty,
    }
}

fn class_type(world: &mut World, class: &str) -> TypeId {
    let name = world.top(class);
    intern(world, Type::Ref { name, exact: false, nullable: true })
}

fn intern(world: &mut World, ty: Type) -> TypeId {
    TypeId(world.pool.types.intern(ty))
}

fn val(world: &mut World, v: Val) -> ValId {
    ValId(world.pool.vals.intern(v))
}
