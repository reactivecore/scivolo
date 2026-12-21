// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala
//! Where a lifted local class is instantiated and named: its constructor calls pass the values
//! it captures, and it is named `Outer$Name$N`.

use super::local_free::{Local, within};
use super::walk::{children, is_class_def};
use crate::Lower;
use names::name_kinds;
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::tags::{FINAL, OBJECT};
use tasty::{SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// What `LambdaLift` records of the local classes and functions it lifts.
#[derive(Default)]
pub struct LiftedTables {
    /// The fields of lifted local classes holding the values they capture.
    pub proxies: Vec<ProxyField>,
    /// The field of each lifted local class holding a value it captures, by class and value.
    pub captured_fields: FxHashMap<Captured, SymbolId>,
    /// The constructor parameter of each lifted local class standing for a value it captures,
    /// by class and value.
    pub captured_params: FxHashMap<Captured, SymbolId>,
    /// The parameter of each secondary constructor of a lifted local class standing for a value
    /// it captures, by constructor and value.
    pub secondary_params: FxHashMap<Captured, SymbolId>,
    /// The methods of local traits taking the local values they use first.
    pub trait_methods: FxHashMap<SymbolId, TraitMethod>,
    /// The method of each lazy value, object or overridden method of a local trait that uses
    /// local values computing it, taking them first.
    pub trait_bodies: FxHashMap<SymbolId, SymbolId>,
    /// The methods of local traits a member of a class of the unit overrides or that have a longer
    /// overload (`trait_overrides`), decided before `LambdaLift`.
    pub trait_overridden: FxHashSet<SymbolId>,
    /// The lazy values, objects and methods of local traits each class gets members for, decided
    /// before `LambdaLift`.
    pub trait_forwards: FxHashMap<SymbolId, Vec<SymbolId>>,
    /// The local classes lifted out of blocks, each with its owner before.
    pub local_classes: FxHashMap<SymbolId, SymbolId>,
    /// The local classes renamed when lifted, each with its name before.
    pub local_names: FxHashMap<SymbolId, String>,
    /// The local classes renamed when lifted, each with the class it was lifted into.
    pub owners: FxHashMap<SymbolId, SymbolId>,
    /// The classes of local objects lifted out of blocks, no longer objects.
    pub objects: FxHashSet<SymbolId>,
    /// The local functions of classes in local classes that read values captured by an enclosing
    /// local class, each with that class, which they are lifted into (dotty's `narrowLogicOwner`).
    pub narrowed: FxHashMap<SymbolId, SymbolId>,
    /// The reads redirected through `this` of the class a narrowed function is lifted into, by
    /// the innermost function they are in; taken by `narrowed::check`.
    pub narrowed_reads: FxHashMap<SymbolId, Vec<super::nested_reads::NarrowedRead>>,
    /// The term each method `LambdaLift` lifted was defined in.
    pub from: FxHashMap<SymbolId, SymbolId>,
    /// The method each function `LambdaLift` lifted became.
    pub to: FxHashMap<SymbolId, SymbolId>,
}

/// A field of a lifted local class holding a value it captures, and the constructor parameter
/// setting it.
#[derive(Clone, Copy)]
pub struct ProxyField {
    pub field: SymbolId,
    pub param: SymbolId,
}

/// A value captured by a lifted local class or constructor, `holder`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Captured {
    pub holder: SymbolId,
    pub value: SymbolId,
}

/// A method of a local trait taking the local values it uses first: its type before, and the
/// values with the parameters standing for them.
#[derive(Clone)]
pub struct TraitMethod {
    pub info_before: TypeId,
    pub params: Vec<ValueParam>,
}

impl TraitMethod {
    /// Records a method of type `info_before` taking `params` standing for `values`.
    pub fn new(info_before: TypeId, values: &[SymbolId], params: &[SymbolId]) -> Self {
        let params = values.iter().zip(params).map(|(&value, &param)| ValueParam { value, param }).collect();
        TraitMethod { info_before, params }
    }
}

/// A local value and the parameter standing for it.
#[derive(Clone, Copy)]
pub struct ValueParam {
    pub value: SymbolId,
    pub param: SymbolId,
}

/// A constructor call `new C(...)` with the innermost method and class definition around it.
pub struct ConstructorCall {
    apply: TNodeId,
    def: Option<SymbolId>,
    class: Option<SymbolId>,
}

/// Finds the constructor calls of unit `root` by the class they instantiate, each class's in
/// `subtrees` order.
pub fn constructor_calls(l: &mut Lower, root: TNodeId) -> FxHashMap<SymbolId, Vec<ConstructorCall>> {
    let mut around = FxHashMap::default();
    let mut todo = vec![(root, None, None)];
    while let Some((n, def, class)) = todo.pop() {
        if matches!(l.tpd.tree(n), Tree::Apply { .. }) {
            around.entry(n).or_insert((def, class));
        }
        let def = if matches!(l.tpd.tree(n), Tree::DefDef { .. }) { l.tpd.sym(n) } else { def };
        let class = if is_class_def(l.tpd, n) { l.tpd.sym(n) } else { class };
        todo.extend(children(l.tpd, n).into_iter().map(|c| (c, def, class)));
    }
    let mut calls: FxHashMap<SymbolId, Vec<ConstructorCall>> = FxHashMap::default();
    for apply in super::walk::subtrees(l.tpd, root) {
        let Tree::Apply { fun, .. } = *l.tpd.tree(apply) else { continue };
        let ctor = super::walk::without_type_args(l.tpd, fun);
        let Tree::Select { qualifier, .. } = *l.tpd.tree(ctor) else { continue };
        let Tree::New { tpt } = *l.tpd.tree(qualifier) else { continue };
        let Some(c) = l.u.class_symbol(l.tpd.tpe(tpt)) else { continue };
        let (def, class) = around.get(&apply).copied().unwrap_or_default();
        calls.entry(c).or_default().push(ConstructorCall { apply, def, class });
    }
    calls
}

/// Passes the values of local class `c`'s free values, or in its class itself its `fields`, first
/// to each of its constructor calls `calls`, those of a secondary constructor to its calls; records
/// the values passed outside the class in `passed`. In classes nested in the class the values stay for `nested_reads` to read from the
/// fields.
pub fn pass_values(
    l: &mut Lower,
    calls: &[ConstructorCall],
    c: &Local,
    fields: &[SymbolId],
    passed: &mut FxHashSet<TNodeId>,
) {
    let (class, free) = (c.class, &c.free);
    for &ConstructorCall { apply: t, def, class: innermost } in calls {
        let Tree::Apply { fun, args } = *l.tpd.tree(t) else { continue };
        let inside = def.is_some_and(|d| within(l, d, class));
        let callee = l.tpd.sym(super::walk::without_type_args(l.tpd, fun));
        let secondary = c.secondaries.iter().find(|s| Some(s.ctor) == callee);
        let mut values = Vec::new();
        for &v in secondary.map_or(&free.values, |s| &s.values) {
            let value = match free.in_methods.iter().position(|&w| w == v) {
                _ if !inside => {
                    let value = l.ident(v, l.tpd.span(fun).end_pos());
                    passed.insert(value);
                    value
                }
                Some(i) if innermost == Some(class) => {
                    let at = l.tpd.span(fun).end_pos();
                    let this = l.this(class, at);
                    l.select(this, fields[i], at)
                }
                _ => l.ident(v, l.tpd.span(fun).end_pos()),
            };
            values.push(value);
        }
        values.extend(l.tpd.items(args).iter().copied());
        let args = l.tpd.list(&values);
        l.tpd.get_mut(t).tree = Tree::Apply { fun, args };
    }
}

/// Names local class `class` in class `outer` `Outer$Name$N`, an object's class `Outer$Name$N$`
/// and no longer an object's but final.
pub fn name_class(l: &mut Lower, class: SymbolId, outer: SymbolId) {
    let class_name = l.u.symbol(class).name.clone();
    l.lifted.local_names.insert(class, class_name.clone());
    l.lifted.owners.insert(class, outer);
    let object = l.u.is_module_class(class);
    let (base, module) = match tasty::module_name(&class_name) {
        Some(m) if object => (m, "$"),
        _ => (class_name.as_str(), ""),
    };
    let flags = l.u.symbol(class).flags.without(OBJECT);
    l.u.set_flags(class, if object { flags.with(FINAL) } else { flags });
    if object {
        l.lifted.objects.insert(class);
    }
    let local = l.fresh_name(outer, &name_kinds::unique_prefix(base));
    let local = [local.as_str(), module].concat();
    let outer_name = l.u.binary_name(outer);
    let outer_name = outer_name.rsplit('.').next().unwrap_or(&outer_name).to_owned();
    let name = match outer_name.strip_suffix('$') {
        Some(module_class) => name_kinds::flat(module_class, &local),
        None => name_kinds::flat(&outer_name, &local),
    };
    l.u.rename(class, &name);
}
