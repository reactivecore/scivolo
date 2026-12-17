//! What the program reaches: functions to compile, classes with instances, modules, and the
//! methods called through vtables, itables and structural calls.

use crate::R;
use crate::classes::{ClassId, Classes, ObjectHeader};
use nir::{Attr, DefnKind, GlobalId, StrId, Type, TypeId};
use rustc_hash::FxHashSet;
use std::collections::BTreeMap;
use vm::World;

pub struct Reach<'w> {
    pub world: &'w mut World,
    pub classes: Classes,
    /// Functions reached and not compiled yet.
    pub queue: Vec<GlobalId>,
    funcs: FxHashSet<GlobalId>,
    /// Classes with instances, whose vtables and itables must be filled.
    pub allocated: Vec<ClassId>,
    allocated_set: FxHashSet<ClassId>,
    /// Modules, in slot order.
    pub modules: Vec<ClassId>,
    pub vcalls: FxHashSet<StrId>,
    pub icalls: FxHashSet<StrId>,
    /// The proxy signatures of structural calls (`dynmethod`), whose proxies the itables hold.
    pub dyncalls: FxHashSet<StrId>,
    /// The C libraries `@link`s of reached definitions name, each with the first class asking.
    pub libraries: BTreeMap<String, String>,
    /// The definitions whose `@link`s `libraries` has.
    attrs_read: FxHashSet<GlobalId>,
    /// The allocated classes and called methods `dispatch_targets` has paired.
    dispatched_classes: usize,
    dispatched_sigs: Vec<StrId>,
    dispatched_set: FxHashSet<StrId>,
}

impl<'w> Reach<'w> {
    /// Starts with nothing reached, for an executable whose objects have `header`.
    pub fn new(world: &'w mut World, header: ObjectHeader) -> Self {
        Reach {
            world,
            classes: Classes::new(header),
            queue: Vec::new(),
            funcs: FxHashSet::default(),
            allocated: Vec::new(),
            allocated_set: FxHashSet::default(),
            modules: Vec::new(),
            vcalls: FxHashSet::default(),
            icalls: FxHashSet::default(),
            dyncalls: FxHashSet::default(),
            libraries: BTreeMap::new(),
            attrs_read: FxHashSet::default(),
            dispatched_classes: 0,
            dispatched_sigs: Vec::new(),
            dispatched_set: FxHashSet::default(),
        }
    }

    /// Links class `name` and its ancestors, records their C libraries and reaches their exports.
    pub fn link(&mut self, name: GlobalId) -> R<ClassId> {
        self.record_libraries(name);
        let first = self.classes.all.len() as ClassId;
        let id = self.classes.link(self.world, name)?;
        self.reach_exported(first).map(|()| id)
    }

    pub fn link_top(&mut self, name: &str) -> R<ClassId> {
        let name = self.world.top(name);
        self.link(name)
    }

    /// Records the C libraries named by `@link` on reached definition `g`, on its owner and on
    /// the owner's ancestors (Scala Native's `Reach.reachAttrs`); none for a definition missing
    /// from the classpath.
    pub fn record_libraries(&mut self, g: GlobalId) {
        let mut pending = vec![g];
        while let Some(g) = pending.pop() {
            if !self.attrs_read.insert(g) {
                continue;
            }
            let Ok(defn) = self.world.defn(g) else { continue };
            let pool = &self.world.pool;
            for attr in &defn.attrs {
                let Attr::Link(name) = attr else { continue };
                let asking = pool.top_name(g).trim_end_matches('$');
                self.libraries.entry(pool.str(*name).to_owned()).or_insert_with(|| asking.to_owned());
            }

            pending.push(self.world.owner(g));
            match &defn.kind {
                DefnKind::Class { parent, traits } | DefnKind::Module { parent, traits } => {
                    pending.extend(parent.iter().chain(traits));
                }
                DefnKind::Trait { traits } => pending.extend(traits),
                _ => {}
            }
        }
    }

    /// The class values of type `ty` belong to, if it is a class or array type.
    pub fn class_of_type(&mut self, ty: TypeId) -> R<Option<ClassId>> {
        Ok(match self.world.pool.ty(ty).clone() {
            Type::Ref { name, .. } => Some(self.link(name)?),
            Type::Array { elem, .. } => Some(self.array_class(elem)?),
            _ => None,
        })
    }

    pub fn array_class(&mut self, elem: TypeId) -> R<ClassId> {
        let name = match self.world.pool.ty(elem) {
            Type::Bool => "BooleanArray",
            Type::Char => "CharArray",
            Type::Byte => "ByteArray",
            Type::Short => "ShortArray",
            Type::Int => "IntArray",
            Type::Long => "LongArray",
            Type::Float => "FloatArray",
            Type::Double => "DoubleArray",
            _ => "ObjectArray",
        };
        self.link_top(&format!("scala.scalanative.runtime.{name}"))
    }

    pub fn is_allocated(&self, cls: ClassId) -> bool {
        self.allocated_set.contains(&cls)
    }

    pub fn allocate(&mut self, cls: ClassId) {
        if self.allocated_set.insert(cls) {
            self.allocated.push(cls);
        }
    }

    /// Reaches function `g`; whether it was new.
    pub fn func(&mut self, g: GlobalId) -> R<bool> {
        if self.funcs.contains(&g) {
            return Ok(false);
        }
        let defn = self.world.defn(g).map_err(|e| e.to_string())?;
        if !matches!(defn.kind, DefnKind::Define { .. }) {
            return Err(format!("{} is not defined here", self.world.name(g)));
        }
        self.funcs.insert(g);
        self.queue.push(g);
        Ok(true)
    }

    /// Reaches module `cls` and its constructor; its slot.
    pub fn module(&mut self, cls: ClassId) -> R<usize> {
        if let Some(slot) = self.modules.iter().position(|&m| m == cls) {
            return Ok(slot);
        }
        self.modules.push(cls);
        self.allocate(cls);
        if let Some(ctor) = self.constructor(cls) {
            self.func(ctor)?;
        }
        Ok(self.modules.len() - 1)
    }

    /// The no-argument constructor of `cls`, if it has one.
    pub fn constructor(&mut self, cls: ClassId) -> Option<GlobalId> {
        let ctor = self.world.member(self.classes.get(cls).name, "RE");
        self.world.defn(ctor).ok().filter(|d| matches!(d.kind, DefnKind::Define { .. })).map(|_| ctor)
    }

    /// Whether classes were allocated or methods called since the last `dispatch_targets`.
    pub fn undispatched(&self) -> bool {
        let mut called = self.vcalls.iter().chain(&self.icalls).chain(&self.dyncalls);
        self.dispatched_classes < self.allocated.len() || called.any(|s| !self.dispatched_set.contains(s))
    }

    /// Finds the method, or for a proxy signature the proxy, of `cls` a call of `sig` reaches.
    pub fn target(&mut self, cls: ClassId, sig: StrId) -> R<Option<GlobalId>> {
        match crate::proxies::is_proxy(self.world.pool.str(sig)) {
            true => crate::proxies::proxy(self.world, &self.classes.lookup_order(cls), sig),
            false => self.classes.resolve(self.world, cls, sig),
        }
    }

    /// The implementations and proxies of called methods in allocated classes not reached
    /// before (Scala Native's `Reach.reachDynamicMethodTargets` for proxies): of the methods
    /// called since the last time in all classes, and of all in the classes allocated since then.
    pub fn dispatch_targets(&mut self) -> R<Vec<GlobalId>> {
        let (old_classes, old_sigs) = (self.dispatched_classes, self.dispatched_sigs.len());
        let called = self.vcalls.iter().chain(&self.icalls).chain(&self.dyncalls).copied();
        let fresh: Vec<StrId> = called.filter(|s| self.dispatched_set.insert(*s)).collect();
        self.dispatched_sigs.extend(fresh);
        self.dispatched_classes = self.allocated.len();
        let mut out = Vec::new();
        for i in 0..self.allocated.len() {
            let first = if i < old_classes { old_sigs } else { 0 };
            for k in first..self.dispatched_sigs.len() {
                let (cls, sig) = (self.allocated[i], self.dispatched_sigs[k]);
                out.extend(self.target(cls, sig)?);
            }
        }
        Ok(out)
    }
}
