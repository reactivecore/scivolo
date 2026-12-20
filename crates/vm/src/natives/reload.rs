//! A new start of the class path's classes, as a new class loader over it gives macro runs.

use crate::heap::{self, LiveObject};
use crate::interp::Func;
use crate::layout::OBJECT_HEADER;
use crate::{CLINIT, Vm};
use nir::GlobalId;
use rustc_hash::{FxHashMap, FxHashSet};

/// The instance of a module and its name.
pub struct Instance {
    pub module: GlobalId,
    pub addr: usize,
}

impl Vm {
    /// Starts the classes of the class path again, as dotty's new macro class loader of a later
    /// run (`MacroClassLoader.init`) loads them anew under the compiler's loader, which keeps the
    /// library's: the modules of classes neither of the library nor of the VM are constructed
    /// again on their next access, their variables hold their initial values again, and every
    /// method is lowered again, so that no code holds a module constructed before; a thread still
    /// running runs the code it holds. Called between macro calls, while no VM code runs on this
    /// thread. Refuses, saying why, if a linked class of the class path
    ///
    /// - has a static initializer (`<clinit>`, e.g. of a companion of `@static` values), which
    ///   does not run again, or comes from a snapshot; nothing changes then;
    /// - has an object other than its module that a program still reaches, e.g. one kept in the
    ///   system properties, which would keep its class. The classes have started again then.
    pub fn reload_class_path(&mut self) -> Result<(), String> {
        let classes = self.class_path_classes();
        self.check_restartable(&classes)?;
        let modules = self.forget_class_path();
        self.check_no_objects(&classes, &modules)
    }

    /// Refuses linked `classes` that cannot start again: one with a static initializer, or from a
    /// snapshot.
    pub fn check_restartable(&mut self, classes: &[GlobalId]) -> Result<(), String> {
        for &class in classes {
            let name = self.world.pool.top_name(class).to_owned();
            let clinit = self.world.member(class, CLINIT);
            if self.world.defn(clinit).is_ok() {
                return Err(format!("{name} has a static initializer"));
            }
            if self.classes.all[self.classes.by_name[&class] as usize].restored {
                return Err(format!("{name} was read from a snapshot"));
            }
        }
        Ok(())
    }

    /// Lists the linked classes neither of the library nor of the VM, sorted by name.
    pub fn class_path_classes(&self) -> Vec<GlobalId> {
        let world = &self.world;
        let mut linked: Vec<_> =
            self.classes.by_name.keys().copied().filter(|&c| !world.of_library(c)).collect();
        linked.sort_by_key(|&c| world.pool.top_name(c));
        linked
    }

    /// Forgets the modules and variables of the class path's classes and the lowered code of all
    /// methods; returns the modules' instances.
    fn forget_class_path(&mut self) -> Vec<Instance> {
        let world = &self.world;
        let forgotten = self.modules.extract_if(|&g, _| !world.of_library(g));
        let modules = forgotten.map(|(module, addr)| Instance { module, addr }).collect();
        self.quotes.uninitialized.retain(|&g| world.of_library(g));
        self.funcs.globals.retain(|&g, _| world.of_library(world.owner(g)));
        for f in &mut self.funcs.all {
            if let Func::Nir { code, retired, .. } = f {
                (*code, *retired) = (None, None);
            }
        }
        modules
    }

    /// Checks by a collection that no object of `classes`, of which the forgotten `modules` are
    /// left out, is reachable. If one is, the objects only `modules` reach are freed by clearing
    /// these; refused then if a thread or a live object may still use a cleared module.
    pub fn check_no_objects(&mut self, classes: &[GlobalId], modules: &[Instance]) -> Result<(), String> {
        let ids: Vec<_> = classes.iter().map(|c| self.classes.by_name[c] as usize).collect();
        if !ids.iter().any(|&id| self.classes.all[id].instantiated) {
            return Ok(());
        }
        let rttis = ids.iter().zip(classes).map(|(&id, &class)| (self.classes.all[id].rtti, class)).collect();
        let live = self.heap.live_objects();
        if let Some(alive) = class_alive(&rttis, &live) {
            if self.has_threads() {
                return Err(self.objects_alive(alive));
            }
            for instance in modules {
                let size = self.class(self.class_of(instance.addr)).size;
                heap::zero(instance.addr + OBJECT_HEADER as usize, (size - OBJECT_HEADER) as usize);
            }
            let live = self.heap.live_objects();
            if let Some(alive) = class_alive(&rttis, &live) {
                return Err(self.objects_alive(alive));
            }
            if let Some(kept) = self.kept_module(modules, &live) {
                return Err(format!("{} is still referred to", self.world.pool.top_name(kept)));
            }
        }
        for id in ids {
            self.classes.all[id].instantiated = false;
        }
        Ok(())
    }

    /// Says that objects of class path class `class` are alive.
    fn objects_alive(&self, class: GlobalId) -> String {
        format!("objects of {} are still alive", self.world.pool.top_name(class))
    }

    /// Finds one of `modules` that a `live` object, a module or a variable of the library holds.
    fn kept_module(&self, modules: &[Instance], live: &[LiveObject]) -> Option<GlobalId> {
        let library = self.modules.values().map(|&addr| {
            let size = self.class(self.class_of(addr)).size as usize;
            LiveObject { addr, size }
        });
        let variables = self.funcs.globals.values().map(|&addr| LiveObject { addr, size: size_of::<u64>() });
        let words: FxHashSet<usize> =
            live.iter().copied().chain(library).chain(variables).flat_map(LiveObject::words).collect();
        modules.iter().find(|m| words.contains(&m.addr)).map(|m| m.module)
    }
}

/// Finds a class of `rttis`, the classes by their metadata's address, that has an object in `live`.
fn class_alive(rttis: &FxHashMap<usize, GlobalId>, live: &[LiveObject]) -> Option<GlobalId> {
    live.iter().find_map(|o| rttis.get(&heap::read::<usize>(o.addr)).copied())
}
