// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeSkelBuilder.scala
//! The parents a class file names.

use super::Gen;
use super::descriptors::class_internal;
use tasty::SymbolId;

impl Gen<'_, '_> {
    /// Determines the superclass and interfaces of class `c`, as internal names: no interface another
    /// parent inherits but super call targets `targets`, each after the ones it extends (dotty's
    /// `directlyInheritedTraits` in `initJClass`); targets of the superclass's interfaces are last.
    pub fn parents(&mut self, c: SymbolId, targets: &[String]) -> (String, Vec<String>) {
        let mut classes = Vec::new();
        for p in self.l.u.parents(c) {
            if let Some(s) = self.l.u.class_symbol(p) {
                classes.push((s, class_internal(&self.l.u.erase(p))));
            }
        }
        let (traits, classes): (Vec<_>, Vec<_>) = classes.into_iter().partition(|p| self.l.u.is_trait(p.0));
        let inherited = |u: &mut tasty::Universe, t| {
            classes.iter().chain(&traits).any(|&(o, _)| o != t && u.derives_from(o, t))
        };
        let mut direct = self.l.u.linearization(c);
        let superclass_at = direct.iter().position(|&b| classes.first().is_some_and(|p| p.0 == b));
        direct.truncate(superclass_at.unwrap_or(direct.len()));
        direct.retain(|&t| t != c && self.l.u.is_trait(t));
        let mut named = Vec::new();
        for &t in direct.iter().rev() {
            let parent = traits.iter().find(|p| p.0 == t).filter(|p| !inherited(self.l.u, p.0));
            let name = parent.map_or_else(|| self.class_name(t), |p| p.1.clone());
            if parent.is_some() || targets.contains(&name) {
                named.push(name);
            }
        }
        let superclass = match classes.first() {
            Some(p) if !self.l.u.is_trait(c) => p.1.clone(),
            _ => "java/lang/Object".into(),
        };
        let mut interfaces: Vec<String> = Vec::new();
        for i in named.into_iter().chain(targets.iter().cloned()) {
            if i != "java/lang/Object" && !interfaces.contains(&i) {
                interfaces.push(i);
            }
        }
        let serializable = "java/io/Serializable";
        if self.l.u.is_module_class(c) && !interfaces.iter().any(|i| i == serializable) {
            interfaces.push(serializable.into());
        }
        (superclass, interfaces)
    }
}
