//! New versions of class path classes the VM has loaded.

use crate::Vm;
use crate::interp::Func;
use crate::natives::reload::Instance;
use nir::GlobalId;
use rustc_hash::FxHashSet;

impl Vm {
    /// Forgets the class path's top-level names `tops`, whose files the class path has new versions
    /// of by now: their next use loads, links and constructs the new version. The classes that
    /// extend one of them are linked and constructed again too, from the files loaded; the other
    /// classes keep their modules. Called between macro calls, as `reload_class_path`, and refuses
    /// as it does, saying why, for the classes it forgets.
    pub fn replace_class_path_tops(&mut self, tops: &[String]) -> Result<(), String> {
        let replaced: FxHashSet<GlobalId> = tops.iter().map(|top| self.world.top(top)).collect();
        let ids: Vec<_> = replaced.iter().filter_map(|c| self.classes.by_name.get(c).copied()).collect();
        let mut relinked = self.class_path_classes();
        relinked.retain(|c| {
            let class = self.class(self.classes.by_name[c]);
            ids.iter().any(|id| class.ancestors.contains(id))
        });
        self.check_restartable(&relinked)?;

        let forgotten: FxHashSet<GlobalId> = replaced.iter().chain(&relinked).copied().collect();
        let modules = self.forget_code_of(&forgotten);
        self.check_no_objects(&relinked, &modules)?;

        relinked.iter().for_each(|c| _ = self.classes.by_name.remove(c));
        self.world.forget_tops(&replaced);
        Ok(())
    }

    /// Forgets the modules, variables and functions of `classes`, and the lowered code and constants
    /// of all methods, which may refer to them; returns the modules' instances.
    fn forget_code_of(&mut self, classes: &FxHashSet<GlobalId>) -> Vec<Instance> {
        let forgotten = self.modules.extract_if(|g, _| classes.contains(g));
        let modules = forgotten.map(|(module, addr)| Instance { module, addr }).collect();
        self.quotes.uninitialized.retain(|g| !classes.contains(g));

        let world = &self.world;
        let keeps = |g: GlobalId| !classes.contains(&world.owner(g));
        self.variadics.retain(|&g, _| keeps(g));
        self.funcs.globals.retain(|&g, _| keeps(g));
        self.funcs.by_name.retain(|&g, _| keeps(g));
        self.funcs.inlinable.retain(|&g, _| keeps(g));
        self.funcs.instantiators.retain(|&(class, _), _| !classes.contains(&class));
        self.funcs.consts.clear();
        for f in &mut self.funcs.all {
            if let Func::Nir { code, retired, .. } = f {
                (*code, *retired) = (None, None);
            }
        }
        modules
    }
}
