// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/linker/Reach.scala

use super::Decls;
use crate::R;
use crate::reach::Reach;
use cranelift_module::FuncId;
use cranelift_object::ObjectModule;
use nir::{DefnKind, GlobalId};
use vm::CLINIT;

/// Reaches the static initializers (`<clinit>`) of all classes on the classpath, used or not, and
/// links their classes (`Reach.reachClinit`). They assign the `@static` fields of companions and
/// register classes for reflective instantiation. Returns them in the order they run: the
/// libraries', then the program's, each sorted by class name.
pub fn reach_all(module: &mut ObjectModule, reach: &mut Reach, decls: &mut Decls) -> R<Vec<FuncId>> {
    let own = reach.world.entry_point_tops();
    let mut tops = reach.world.library_entry_point_tops();
    tops.retain(|top| own.binary_search(top).is_err());
    tops.extend(own);

    let mut initializers = Vec::new();
    for clinit in defined(reach, &tops) {
        let class = reach.world.owner(clinit);
        reach.link(class)?;
        initializers.push(decls.func(module, reach, clinit)?);
    }
    Ok(initializers)
}

/// Refuses a program with static initializers, which an executable of a single method does not run.
pub fn refuse_own(reach: &mut Reach) -> R<()> {
    let own = reach.world.entry_point_tops();
    match defined(reach, &own).first() {
        Some(&clinit) => Err(format!("--entry does not run {}", reach.world.name(clinit))),
        None => Ok(()),
    }
}

/// The static initializers the classes `tops` define.
fn defined(reach: &mut Reach, tops: &[String]) -> Vec<GlobalId> {
    let mut clinits = Vec::new();
    for top in tops {
        let class = reach.world.top(top);
        let clinit = reach.world.member(class, CLINIT);
        if reach.world.defn(clinit).is_ok_and(|d| matches!(d.kind, DefnKind::Define { .. })) {
            clinits.push(clinit);
        }
    }
    clinits
}
