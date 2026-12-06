//! Classes read from the Java sources and the jars' class files, entered with their nested
//! classes.

use super::super::super::{SymbolId, Universe};
use super::super::class;
use classfile::{ACC_PRIVATE, ACC_PROTECTED, ACC_PUBLIC, ACC_STATIC, ClassInfo, Scala};
use std::sync::Arc;

/// Enters class `info` of Java access flags `access` into `owner` as `name` with its nested
/// classes, the static ones into its object's class, the others into it (dotty's
/// `enterOwnInnerClasses`): the class, its object's class and its object, none if its signature
/// is refused. A nested class is read from the jars, else from the JDK.
pub fn enter(u: &mut Universe, owner: SymbolId, name: &str, info: &ClassInfo, access: u16) -> Vec<SymbolId> {
    let Some(entered) = class::enter(u, owner, name, info, access) else { return Vec::new() };
    for nested in &info.inner_classes {
        let (Some(outer), Some(simple)) = (&nested.outer, &nested.name) else { continue };
        if *outer != info.name {
            continue;
        }
        let inner = java_class(u, &nested.inner).or_else(|| u.jdk_class(&nested.inner));
        let Some(inner) = inner else { continue };
        let owner = if nested.flags & ACC_STATIC != 0 { entered[1] } else { entered[0] };
        let access = inner.access & !(ACC_PUBLIC | ACC_PROTECTED | ACC_PRIVATE) | nested.flags;
        enter(u, owner, simple, &inner, access);
    }
    entered
}

/// Reads the class of internal name `internal` from the Java sources, else the jars' class files;
/// none if they lack it, it is no class file, or it is refused, which counts as a refused lookup:
/// a class file compiled from Scala, or a Java source's class of a name not found.
pub fn java_class(u: &mut Universe, internal: &str) -> Option<Arc<ClassInfo>> {
    let classes = u.loaders.java_classes.as_mut()?;
    if !classes.read.contains_key(internal) {
        let info = if classes.sources.declares(internal) {
            let sources = classes.sources.clone();
            classes.read.insert(internal.to_owned(), None);
            let info = sources.class_info(u, internal);
            info.map(Some).map_err(|e| format!("Java source class `{}`: {e}", dotted(internal)))
        } else {
            let jar = *classes.jars.get(internal)?;
            let info = u.library.read_class(jar, internal).ok().and_then(|b| classfile::read(&b).ok());
            match info.map(|i| (i.scala.clone(), i)) {
                Some((Some(Scala::Tasty), _)) => {
                    Err(format!("Scala 3 class file `{}` of a jar without its TASTy file", dotted(internal)))
                }
                Some((Some(Scala::Pickle(pickle)), _)) => {
                    u.loaders.java_classes.as_mut()?.pickles.insert(internal.to_owned(), pickle);
                    Ok(None)
                }
                Some((Some(Scala::Artifact), _)) => Ok(None),
                info => Ok(info.map(|(_, i)| i)),
            }
        };
        let classes = u.loaders.java_classes.as_mut()?;
        let info = info.unwrap_or_else(|e| {
            classes.refused.insert(internal.to_owned(), e);
            None
        });
        classes.read.insert(internal.to_owned(), info.map(Arc::new));
    }
    let classes = u.loaders.java_classes.as_mut()?;
    if let Some(refusal) = classes.refused.get(internal) {
        classes.refused_lookups.count += 1;
        classes.refused_lookups.last.clone_from(refusal);
    }
    classes.read.get(internal).cloned().flatten()
}

/// Returns internal name `internal` with dots for its slashes.
pub fn dotted(internal: &str) -> String {
    internal.replace('/', ".")
}
