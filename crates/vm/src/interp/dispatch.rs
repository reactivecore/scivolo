use super::{Flow, FuncId};
use crate::class::ClassId;
use crate::{Vm, VmError};
use nir::{DefnKind, GlobalId, StrId, Type, TypeId};

/// Where methods of class `cls` are looked up: its class chain, then the traits of each class
/// in the chain, later-mixed traits first; `parent` and `traits` give a class's.
pub fn lookup_order<'a>(
    cls: u32,
    parent: impl Fn(u32) -> Option<u32>,
    traits: impl Fn(u32) -> &'a [u32],
) -> Vec<u32> {
    let mut order = Vec::new();
    let mut c = Some(cls);
    while let Some(id) = c {
        order.push(id);
        c = parent(id);
    }
    for id in order.clone() {
        push_traits(id, &traits, &mut order);
    }
    order
}

fn push_traits<'a>(id: u32, traits: &impl Fn(u32) -> &'a [u32], order: &mut Vec<u32>) {
    for &t in traits(id).iter().rev() {
        if !order.contains(&t) {
            order.push(t);
            push_traits(t, traits, order);
        }
    }
}

impl Vm {
    /// The instance of module `name`, constructed on first access; other threads wait until the
    /// constructing thread is done. A module whose construction fails keeps its instance, as in
    /// Scala Native; in a macro expansion it fails as a JVM class (`module_failed`).
    pub fn module(&mut self, name: GlobalId) -> Flow<usize> {
        if let Some(&obj) = self.modules.get(&name) {
            if !self.threads.initializing.is_empty() {
                self.await_module(name)?;
            }
            if !self.quotes.uninitialized.is_empty() && self.quotes.uninitialized.contains(&name) {
                return self.uninitialized_module(name);
            }
            return Ok(obj);
        }
        let cls = self.link(name)?;
        let obj = self.alloc_object_in(cls, crate::object::Space::Permanent);
        self.modules.insert(name, obj);
        let me = self.threads.sched.current;
        self.threads.initializing.insert(name, (me, Vec::new()));
        let noted = self.quotes.current.unsupported.is_some();
        let result = self.construct_module(name, obj);
        if let Some((_, waiters)) = self.threads.initializing.remove(&name) {
            for id in waiters {
                self.threads.sched.wake_if(id, crate::threads::Wait::Monitor);
            }
        }
        match result {
            Err(u) if self.quotes.host.is_some() => Err(self.module_failed(name, u, noted)),
            result => result.map(|()| obj),
        }
    }

    /// Module `name`, remembered in `cell` unless a module is being constructed.
    pub fn cached_module(&mut self, cell: &std::cell::Cell<u64>, name: GlobalId) -> Flow {
        let obj = self.module(name)? as u64;
        if self.threads.initializing.is_empty() {
            cell.set(obj);
        }
        Ok(obj)
    }

    fn construct_module(&mut self, name: GlobalId, obj: usize) -> Flow<()> {
        let init = self.world.member(name, "RE");
        if self.world.defn(init).is_ok() {
            self.call_global(init, &[obj as u64])?;
        }
        if self.world.pool.top_name(name) == "scala.scalanative.reflect.Reflect$" {
            self.register_reflective_classes()?;
        }
        Ok(())
    }

    /// Waits in state `WAITING`, not interruptible, while another thread constructs module
    /// `name`, as Scala Native's `waitForModuleInitialization` waits on the class monitor.
    fn await_module(&mut self, name: GlobalId) -> Flow<()> {
        let me = self.threads.sched.current;
        let mut before = None;
        loop {
            let owner = self.threads.initializing.get(&name).map(|&(owner, _)| owner);
            if owner.is_none_or(|o| o == me || self.acts_as(o)) {
                break;
            }
            match self.threads.initializing.get_mut(&name) {
                Some((_, waiters)) if before.is_some() => waiters.push(me),
                _ => {
                    before = Some(self.set_thread_state("Waiting")?);
                    continue;
                }
            }
            if !self.block(crate::threads::Wait::Monitor, None) {
                break;
            }
        }
        match before {
            Some(state) => self.put_thread_state(state).map(|_| ()),
            None => Ok(()),
        }
    }

    /// The implementation of method `sig` for the class of `obj`.
    pub fn virtual_method(&mut self, obj: usize, sig: StrId) -> Flow<FuncId> {
        let cls = self.class_of(obj);
        if let Some(&f) = self.classes.vtables.get(&(cls, sig)) {
            return Ok(f);
        }
        let target = match self.resolve(cls, sig)? {
            Some(target) => Some(target),
            None => self.bridge(cls, sig)?,
        };
        let Some(target) = target else {
            let what = format!("{}::{}", self.class_name(cls), self.world.pool.str(sig));
            return Err(VmError::Unsupported(format!("no method {what}")).into());
        };
        let f = self.func(target)?;
        self.classes.vtables.insert((cls, sig), f);
        Ok(f)
    }

    /// The first concrete definition of `sig` in `cls`'s lookup order.
    pub fn resolve(&mut self, cls: ClassId, sig: StrId) -> Flow<Option<GlobalId>> {
        for id in self.lookup_order(cls) {
            if let Some(g) = self.defined(id, sig)? {
                return Ok(Some(g));
            }
        }
        Ok(None)
    }

    pub fn lookup_order(&self, cls: ClassId) -> Vec<ClassId> {
        lookup_order(cls, |id| self.class(id).parent, |id| &self.class(id).traits)
    }

    fn defined(&mut self, id: ClassId, sig: StrId) -> Flow<Option<GlobalId>> {
        let owner = self.class(id).name;
        let g = GlobalId(self.world.pool.globals.intern(nir::Global::Member(owner, sig)));
        Ok(match self.world.defn(g) {
            Ok(d) if matches!(d.kind, DefnKind::Define { .. }) => Some(g),
            _ => None,
        })
    }

    /// The class values of type `ty` belong to, if it is a class or array type.
    pub fn class_of_type(&mut self, ty: TypeId) -> Flow<Option<ClassId>> {
        Ok(match self.world.pool.ty(ty).clone() {
            Type::Ref { name, .. } => Some(self.link(name)?),
            Type::Array { elem, .. } => Some(self.array_class(elem)?),
            _ => None,
        })
    }

    pub fn is_instance(&mut self, obj: usize, ty: TypeId) -> Flow<bool> {
        if obj == 0 {
            return Ok(false);
        }
        let Some(target) = self.class_of_type(ty)? else {
            return Err(VmError::Unsupported("type test against a non-class type".into()).into());
        };
        Ok(self.is_subclass(self.class_of(obj), target))
    }

    /// `obj` if it is null or an instance of class type `ty`, whose class `cell` caches;
    /// otherwise a thrown `ClassCastException`.
    pub fn cast(&mut self, obj: u64, ty: TypeId, cell: &std::cell::Cell<u64>) -> Flow {
        if obj == 0 {
            return Ok(0);
        }
        if cell.get() == 0 {
            let Some(target) = self.class_of_type(ty)? else { return Ok(obj) };
            cell.set(target as u64 + 1);
        }
        let (from, to) = (self.class_of(obj as usize), cell.get() as ClassId - 1);
        if !self.is_subclass(from, to) {
            let (from, to) = (self.class(from).rtti as u64, self.class(to).rtti as u64);
            self.throw_runtime("D14throwClassCastR_R_nEO", &[from, to])?;
        }
        Ok(obj)
    }
}
