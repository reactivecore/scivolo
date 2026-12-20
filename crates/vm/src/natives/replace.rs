//! New versions of class path classes the VM has loaded.

use crate::Vm;
use nir::GlobalId;
use rustc_hash::FxHashSet;

impl Vm {
    /// Forgets the class path's top-level names `tops`, whose files the class path has new versions
    /// of by now: their next use loads, links and constructs the new version. The classes that
    /// extend one of them are linked again too, from the files loaded, and every class of the class
    /// path starts again as in `reload_class_path`, so that no module keeps a value an old version
    /// gave. Called between macro calls, and refuses as `reload_class_path` does, saying why.
    pub fn replace_class_path_tops(&mut self, tops: &[String]) -> Result<(), String> {
        let replaced: FxHashSet<GlobalId> = tops.iter().map(|top| self.world.top(top)).collect();
        let ids: Vec<_> = replaced.iter().filter_map(|c| self.classes.by_name.get(c).copied()).collect();
        let mut relinked = self.class_path_classes();
        relinked.retain(|c| {
            let class = self.class(self.classes.by_name[c]);
            ids.iter().any(|id| class.ancestors.contains(id))
        });
        self.reload_class_path()?;

        let forgotten: FxHashSet<GlobalId> = replaced.iter().chain(&relinked).copied().collect();
        self.forget_functions_of(&forgotten);
        relinked.iter().for_each(|c| _ = self.classes.by_name.remove(c));
        self.world.forget_tops(&replaced);
        Ok(())
    }

    /// Forgets the functions of `classes`, and the constants of all methods, which may refer to
    /// them.
    fn forget_functions_of(&mut self, classes: &FxHashSet<GlobalId>) {
        let world = &self.world;
        let keeps = |g: GlobalId| !classes.contains(&world.owner(g));
        self.variadics.retain(|&g, _| keeps(g));
        self.funcs.by_name.retain(|&g, _| keeps(g));
        self.funcs.inlinable.retain(|&g, _| keeps(g));
        self.funcs.instantiators.retain(|&(class, _), _| !classes.contains(&class));
        self.funcs.consts.clear();
    }
}
