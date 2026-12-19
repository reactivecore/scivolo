//! The whole program as a first translation reached it: which classes have instances, and so which
//! method a virtual call can reach.

use crate::R;
use crate::classes::{ClassId, Classes, Kind, is_virtual};
use crate::reach::Reach;
use nir::{GlobalId, Pool, StrId, Type, TypeId, Val, ValId};
use rustc_hash::{FxHashMap, FxHashSet};
use vm::World;

pub struct ClosedWorld {
    pub classes: Classes,
    /// The classes with instances that are or extend each class and trait.
    instances: FxHashMap<ClassId, Vec<ClassId>>,
    allocated: FxHashSet<GlobalId>,
    /// The methods that name a class the classpath lacks, as `Reach::incomplete`.
    pub incomplete: FxHashSet<GlobalId>,
    /// The only method a call of a signature on a class can reach, `None` if there are several.
    targets: FxHashMap<(ClassId, StrId), Option<GlobalId>>,
}

impl ClosedWorld {
    /// Takes the `classes` of the whole program, of which `allocated` have instances, and its
    /// `incomplete` methods.
    pub fn new(classes: Classes, allocated: &[ClassId], incomplete: FxHashSet<GlobalId>) -> Self {
        let mut instances: FxHashMap<ClassId, Vec<ClassId>> = FxHashMap::default();
        for &cls in allocated {
            for &ancestor in &classes.get(cls).ancestors {
                instances.entry(ancestor).or_default().push(cls);
            }
        }
        let allocated = allocated.iter().map(|&cls| classes.get(cls).name).collect();
        ClosedWorld { classes, instances, allocated, incomplete, targets: FxHashMap::default() }
    }

    /// Finds the classes and traits that only one class with instances is or extends, with that one.
    pub fn only_instances(&self) -> FxHashMap<GlobalId, GlobalId> {
        let name = |cls| self.classes.get(cls).name;
        let only = self.instances.iter().filter(|(_, classes)| classes.len() == 1);
        only.map(|(&cls, classes)| (name(cls), name(classes[0]))).collect()
    }

    /// Refuses a program in which `reach` found a class with instances this closed world lacks,
    /// whose methods the calls made direct would miss.
    pub fn check(&self, reach: &Reach) -> R<()> {
        let names = reach.allocated.iter().map(|&cls| reach.classes.get(cls).name);
        match names.into_iter().find(|name| !self.allocated.contains(name)) {
            Some(name) => Err(format!("{} has instances only in optimized code", reach.world.name(name))),
            None => Ok(()),
        }
    }

    /// Finds the method a call of `sig` on receiver `obj` reaches if there is only one: of a
    /// module, of an object whose exact class is known, a method that is not virtual, or one that
    /// all classes with instances of the receiver's type share.
    pub fn target(&mut self, world: &mut World, obj: ValId, sig: StrId) -> Option<GlobalId> {
        let (name, exact) = class_of(&world.pool, obj)?;
        let cls = self.classes.find(name)?;
        let fixed = exact || self.classes.get(cls).kind == Kind::Module || !is_virtual(world.pool.str(sig));
        if fixed {
            return self.classes.resolve(world, cls, sig).ok().flatten();
        }
        if let Some(&known) = self.targets.get(&(cls, sig)) {
            return known;
        }
        let target = self.sole_target(world, cls, sig);
        self.targets.insert((cls, sig), target);
        target
    }

    /// Determines whether the static type of local `obj` is a class that is or extends that of `ty`.
    pub fn upcast(&self, pool: &Pool, obj: ValId, ty: TypeId) -> bool {
        let (Some((from, _)), Type::Ref { name: to, .. }) = (class_of(pool, obj), pool.ty(ty)) else {
            return false;
        };
        match (self.classes.find(from), self.classes.find(*to)) {
            (Some(from), Some(to)) => self.classes.get(from).ancestors.contains(&to),
            _ => false,
        }
    }

    /// Determines whether an object of the type `class`, or with `exact` of that class itself, is an
    /// instance of `wanted`, if that is the same for all classes with instances.
    pub fn is_instance(&self, class: GlobalId, exact: bool, wanted: GlobalId) -> Option<bool> {
        let (class, wanted) = (self.classes.find(class)?, self.classes.find(wanted)?);
        let is = |cls: ClassId| self.classes.get(cls).ancestors.contains(&wanted);
        if is(class) || exact {
            return Some(is(class));
        }
        let instances = self.instances.get(&class)?;
        let some = is(*instances.first()?);
        instances.iter().all(|&cls| is(cls) == some).then_some(some)
    }

    /// The method all classes with instances of `cls` have for `sig`; `None` if two differ, one
    /// has none or there are no instances.
    fn sole_target(&mut self, world: &mut World, cls: ClassId, sig: StrId) -> Option<GlobalId> {
        let mut sole = None;
        for &instance in self.instances.get(&cls)? {
            let target = self.classes.resolve(world, instance, sig).ok().flatten()?;
            if *sole.get_or_insert(target) != target {
                return None;
            }
        }
        sole
    }
}

/// The class of the static type of local `obj`, and whether the object is of exactly that class.
pub fn class_of(pool: &Pool, obj: ValId) -> Option<(GlobalId, bool)> {
    let Val::Local(_, ty) = *pool.val(obj) else { return None };
    match *pool.ty(ty) {
        Type::Ref { name, exact, .. } => Some((name, exact)),
        _ => None,
    }
}
