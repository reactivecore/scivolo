// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/sbt/ExtractDependencies.scala
//   compiler/src/dotty/tools/dotc/typer/Synthesizer.scala

use super::zinc_names::{binary_class_name, class_name, java_class_name, zinc_name};
use super::{
    BinaryDependency, ClassDependency, Context, Dependencies, ExtractDependencies, Found, MirrorUse, UsedName,
};
use names::nme;
use rustc_hash::FxHashSet;
use tasty::tags::STATIC;
use tasty::{ClassOrigin, Kind, SymbolId, Universe};

impl ExtractDependencies {
    /// Records that the class owning `owner` in file `file` uses name `name`, a type's if its
    /// second is set, and the children of the sealed class of that name if `sealed` (dotty's
    /// `addUsedRawName`).
    pub fn add_used_name(
        &mut self,
        u: &Universe,
        (owner, file): (SymbolId, usize),
        name: (String, bool),
        sealed: bool,
    ) {
        let Some(found) = self.found_in(u, owner, file) else { return };
        let scope = found.names.entry(name).or_insert(false);
        *scope |= sealed;
    }

    /// Records that the class owning `owner` in file `file` depends on class `on` in `context`
    /// (dotty's `addClassDependency`).
    pub fn add_class_dependency(
        &mut self,
        u: &Universe,
        (owner, file): (SymbolId, usize),
        on: SymbolId,
        context: Context,
    ) {
        let Some(found) = self.found_in(u, owner, file) else { return };
        found.classes.insert((on, context));
    }

    /// Records that the class owning `at.0` in file `at.1` depends on the class of mirror `m`:
    /// on its primary constructor for a product mirror, on its children for a sum mirror
    /// (dotty's `Synthesizer.productMirror` and `sumMirror`).
    pub fn add_mirror(&mut self, u: &mut Universe, at: (SymbolId, usize), m: MirrorUse) {
        self.add_class_dependency(u, at, m.class, Context::MemberRef);
        let name = match m.sum {
            true => Some(zinc_name(u, m.class)),
            false => {
                let constructors = u.decl(m.class, nme::CONSTRUCTOR).unwrap_or_default();
                constructors.first().map(|&c| zinc_name(u, c))
            }
        };
        if let Some(name) = name {
            self.add_used_name(u, at, name, m.sum);
        }
    }

    /// The dependencies of the class not local closest to `owner`, else of the class
    /// responsible for the imports of file `file` (dotty's `resolveDependencyFromClass`).
    fn found_in(&mut self, u: &Universe, owner: SymbolId, file: usize) -> Option<&mut Found> {
        let class = match non_local_enclosing_class(u, owner) {
            Some(c) if u.symbol(c).kind != Kind::Package => c,
            _ => *self.responsible.get(&file)?,
        };
        Some(self.found.entry(class).or_default())
    }

    /// Turns what was recorded into what Zinc is told (dotty's `sendToZinc`): a class of the
    /// run's sources as a class dependency, unless it is in the source of the dependent class
    /// and the dependency is not by inheritance; a class of a Java source or one an earlier run
    /// compiled from the sources also as a class dependency; a class of the class path as a
    /// binary dependency; nothing for a class without a file.
    pub fn dependencies(self, u: &mut Universe) -> Dependencies {
        let mut out = Dependencies::default();
        let (mut classes, mut binaries, mut used) =
            (FxHashSet::default(), FxHashSet::default(), FxHashSet::default());
        for (&from, found) in &self.found {
            let from_name = class_name(u, from);
            let Some(&source) = self.run_classes.get(&from) else { continue };
            for ((name, _), &sealed) in &found.names {
                used.insert(UsedName { class: from_name.clone(), name: name.clone(), sealed });
            }
            for &(on, context) in &found.classes {
                let inheritance = matches!(context, Context::Inheritance | Context::LocalInheritance);
                if let Some(&file) = self.run_classes.get(&on) {
                    if inheritance || file != source {
                        classes.insert(ClassDependency {
                            from: from_name.clone(),
                            context,
                            on: class_name(u, on),
                        });
                    }
                    continue;
                }
                let origin = match u.class_origin(on) {
                    None => continue,
                    Some(o @ (ClassOrigin::JavaSource | ClassOrigin::EarlierRun)) => {
                        let on = match o {
                            ClassOrigin::JavaSource => java_class_name(u, on),
                            _ => class_name(u, on),
                        };
                        classes.insert(ClassDependency { from: from_name.clone(), context, on });
                        continue;
                    }
                    Some(ClassOrigin::Jdk) => None,
                    Some(ClassOrigin::Entry { entry, file }) => Some((entry, file)),
                };
                let binary = binary_class_name(u, on, origin.is_none());
                binaries.insert(BinaryDependency {
                    source,
                    from: from_name.clone(),
                    context,
                    binary,
                    origin,
                });
            }
        }
        out.classes = classes.into_iter().collect();
        out.binaries = binaries.into_iter().collect();
        out.used = used.into_iter().collect();
        out.classes.sort();
        out.binaries.sort();
        out.used.sort();
        out
    }
}

/// The class not local closest to `owner` (dotty's `nonLocalEnclosingClass`): the enclosing class
/// of the outermost term among the owners, a package if there is no class.
fn non_local_enclosing_class(u: &Universe, owner: SymbolId) -> Option<SymbolId> {
    let mut class = enclosing_class(u, owner)?;
    let mut s = class;
    while u.symbol(s).kind != Kind::Package {
        if u.symbol(s).kind.is_term() {
            class = enclosing_class(u, s)?;
            s = class;
        } else {
            s = u.symbol(s).owner?;
        }
    }
    Some(class)
}

/// Whether `s` is owned by a term, directly or through classes (dotty's `isLocal`).
pub fn is_local(u: &Universe, s: SymbolId) -> bool {
    let mut s = s;
    while let Some(o) = u.symbol(s).owner {
        match u.symbol(o).kind {
            Kind::Package => return false,
            k if k.is_term() => return true,
            _ => s = o,
        }
    }
    false
}

/// The class or package `s` is or is in, refinement classes skipped and the class of a static
/// term (an enum case, a Java static) too (dotty's `enclosingClass`).
pub fn enclosing_class(u: &Universe, mut s: SymbolId) -> Option<SymbolId> {
    let mut skip = false;
    loop {
        let sym = u.symbol(s);
        let static_term = sym.kind.is_term() && sym.flags.has(STATIC);
        match sym.kind {
            Kind::Package => return Some(s),
            Kind::Class if !skip && sym.name != nme::REFINE_CLASS => return Some(s),
            Kind::Class => skip = false,
            _ => skip |= static_term,
        }
        s = sym.owner?;
    }
}
