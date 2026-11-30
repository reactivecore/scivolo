//! The Java classes of the jars' class files, entered on lookup with their nested classes
//! (ADR 0107), and the Scala 2 classes of their pickles (ADR 0128).

mod pickles;

use super::super::{SymbolId, Universe, encode, module_class_name};
use super::class;
use super::java_sources::JavaSources;
use crate::defn::{SCALA_NATIVE, SCALA_NATIVE_DIR};
use crate::shared_map::{SharedMap, SharedSet};
use crate::types::NameId;
use classfile::{ACC_MODULE, ACC_PRIVATE, ACC_PROTECTED, ACC_PUBLIC, ACC_STATIC, ClassInfo, Jdk, Scala};
use pickles::{Completed, scala2_class};
use rustc_hash::FxHashSet;
use std::sync::{Arc, Mutex, PoisonError};

/// The Java class files of the jars and the Java sources: the jar of each class by internal
/// name, each class read once, the refusals of the classes read but refused (Scala 2 class files
/// and members refused, Java sources' classes of a name not found), the lookups that found one,
/// and the Scala 2 pickles (ADR 0128). A clone shares what is read so far with the original
/// (ADR 0147).
#[derive(Clone, Default)]
pub struct JavaClasses {
    jars: SharedMap<String, usize>,
    /// The indices of the jars read.
    read_jars: Vec<usize>,
    sources: JavaSources,
    read: SharedMap<String, Option<Arc<ClassInfo>>>,
    refused: SharedMap<String, String>,
    refused_lookups: RefusedLookups,
    /// The Scala 2 pickles read and not entered yet, by internal name.
    pickles: SharedMap<String, Vec<u8>>,
    /// The refusals of the members of Scala 2 classes not entered, by class and name.
    refused_members: SharedMap<(SymbolId, NameId), String>,
    /// The classes entered from Scala 2 pickles.
    pickled: SharedSet<SymbolId>,
    /// How many Scala 2 pickles are being entered, one entering the next.
    depth: usize,
    /// The Scala 2 pickles entered while another was.
    completed: Vec<Completed>,
}

/// The lookups that found a refused class: how many, and the last one's refusal.
#[derive(Clone, Default)]
struct RefusedLookups {
    count: usize,
    last: String,
}

impl JavaClasses {
    /// Determines whether a jar holds class `internal`.
    pub fn in_jars(&self, internal: &str) -> bool {
        self.jars.contains_key(internal)
    }

    /// Determines the index of the jar that holds class `internal`.
    pub fn jar_of(&self, internal: &str) -> Option<usize> {
        self.jars.get(internal).copied()
    }

    /// Determines whether the class files of jar `jar` are read, it being no JDK stand-in.
    pub fn reads_jar(&self, jar: usize) -> bool {
        self.read_jars.contains(&jar)
    }

    /// Determines whether a Java source of the run declares class `internal`.
    pub fn in_sources(&self, internal: &str) -> bool {
        self.sources.declares(internal)
    }

    /// Determines whether a jar's class file or a Java source declares class `internal`.
    pub fn declares(&self, internal: &str) -> bool {
        self.in_jars(internal) || self.sources.declares(internal)
    }
}

impl Universe {
    /// Makes the Java classes of the class files of the jars of indices `read` known and enters
    /// their packages: those of no TASTy file the JDK view does not provide. The library's
    /// runtime stubs of these classes are dropped. Without a class or TASTy file of Scala Native's
    /// API among them, package `scala.scalanative` is no member of `scala`, as on dotty's JVM
    /// class path; TASTy still refers to it.
    pub fn use_java_classfiles(&mut self, read: &[usize]) -> std::io::Result<()> {
        let mut jars = self.library.java_classes(read)?;
        let native = jars.keys().any(|n| n.starts_with(SCALA_NATIVE_DIR))
            || self.library.has_tasty_under(SCALA_NATIVE_DIR, read);
        if !native && let Some(p) = self.package(SCALA_NATIVE) {
            self.unenter(p);
        }
        let jdk = self.jdk.clone();
        jars.retain(|name, _| !jdk_provides(jdk.as_deref(), name));
        let packages: FxHashSet<String> =
            jars.keys().filter_map(|n| n.rsplit_once('/')).map(|(p, _)| p.replace('/', ".")).collect();
        for p in packages {
            self.enter_package(&p);
        }
        let stubs: Vec<SymbolId> = self.java_stubs.iter().copied().collect();
        for s in stubs {
            let full = self.full_name(s).replace('.', "/");
            if jars.contains_key(full.strip_suffix('$').unwrap_or(&full)) {
                self.unenter(s);
                self.java_stubs.remove(&s);
            }
        }
        let jars = SharedMap::from(jars);
        self.java_classes = Some(JavaClasses { jars, read_jars: read.to_vec(), ..JavaClasses::default() });
        self.class_file_misses.clear();
        Ok(())
    }

    /// Determines whether package `owner`'s member `name` is a package `use_java_classfiles` took
    /// out of it, which TASTy still refers to.
    pub fn is_hidden_package(&self, owner: SymbolId, name: &str) -> bool {
        let prefix = self.full_name(owner);
        let full = if prefix.is_empty() { name.to_owned() } else { format!("{prefix}.{name}") };
        self.package(&full).is_some_and(|p| !self.symbol(owner).decls.contains(&p))
    }

    /// Tells whether a jar given to `use_java_classfiles` has a class file of internal name
    /// `internal`, also one with TASTy beside it.
    pub fn has_class_file(&self, internal: &str) -> bool {
        let Some(classes) = &self.java_classes else { return false };
        classes.read_jars.iter().any(|&jar| self.library.has_class(jar, internal))
    }

    /// Makes the classes of Java sources `sources` known and enters their packages; they shadow
    /// the jars' classes of the same names. Needs `use_java_classfiles` first.
    pub fn use_java_sources(&mut self, sources: JavaSources) {
        for p in sources.packages() {
            self.enter_package(&p);
        }
        if let Some(classes) = self.java_classes.as_mut() {
            classes.sources = sources;
        }
        self.class_file_misses.clear();
    }

    /// The Java sources `use_java_sources` made known, if any.
    pub fn java_sources(&self) -> Option<JavaSources> {
        self.java_classes.as_ref().map(|c| c.sources.clone())
    }

    /// Counts the lookups that found a refused class or member: a jar's Scala 2 class file, or
    /// member of one, whose pickle this reader refuses (a class `p.C`, its member `m`, or the
    /// package object `p.package` of a name `p` lacks), a Scala 3 class file without TASTy, or a
    /// Java source's class of a name not found.
    pub fn refused_lookups(&self) -> usize {
        self.java_classes.as_ref().map_or(0, |c| c.refused_lookups.count)
    }

    /// The refusal of the last lookup `refused_lookups` counts.
    pub fn last_refused_lookup(&self) -> Option<&str> {
        let last = &self.java_classes.as_ref()?.refused_lookups.last;
        (!last.is_empty()).then_some(last.as_str())
    }

    /// Reads the class of internal name `internal` from the Java sources, the jars' class files,
    /// else the JDK.
    pub fn java_class_info(&mut self, internal: &str) -> Option<Arc<ClassInfo>> {
        java_class(self, internal).or_else(|| self.jdk_class(internal))
    }

    /// Whether the universe uses the jars' Java class files, as a compile for the JVM does.
    pub fn uses_java_classfiles(&self) -> bool {
        self.java_classes.is_some()
    }

    /// Enters class `name` of package `pkg` (an object `C$` stands for its class `C`) from
    /// a jar's class file with its nested classes, if the universe uses the jars' class files and
    /// the package lacks the class and its object: the declarations named `name` entered.
    pub fn classpath_decl(&mut self, pkg: SymbolId, name: NameId) -> Vec<SymbolId> {
        if self.java_classes.is_none() {
            return Vec::new();
        }
        let name = self.name(name).to_owned();
        let class = name.strip_suffix('$').unwrap_or(&name);
        let outer = self.full_name(pkg).replace('.', "/");
        let file = encode(class);
        let internal = if outer.is_empty() { file } else { format!("{outer}/{file}") };
        let names = [class.to_owned(), module_class_name(class)];
        let defined = self.symbol(pkg).decls.iter().any(|&d| names.contains(&self.symbol(d).name));
        if class.contains(['$', '/']) || defined {
            return Vec::new();
        }
        let Some(info) = java_class(self, &internal) else {
            if let Some(entered) = scala2_class(self, pkg, class, &internal) {
                return entered.into_iter().filter(|&d| self.symbol(d).name == name).collect();
            }
            self.look_up_scala2_package_object(pkg);
            return Vec::new();
        };
        if info.access & ACC_MODULE != 0 {
            return Vec::new();
        }
        let entered = enter(self, pkg, class, &info, info.access);
        entered.into_iter().filter(|&d| self.symbol(d).name == name).collect()
    }
}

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
    let classes = u.java_classes.as_mut()?;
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
                    u.java_classes.as_mut()?.pickles.insert(internal.to_owned(), pickle);
                    Ok(None)
                }
                Some((Some(Scala::Artifact), _)) => Ok(None),
                info => Ok(info.map(|(_, i)| i)),
            }
        };
        let classes = u.java_classes.as_mut()?;
        let info = info.unwrap_or_else(|e| {
            classes.refused.insert(internal.to_owned(), e);
            None
        });
        classes.read.insert(internal.to_owned(), info.map(Arc::new));
    }
    let classes = u.java_classes.as_mut()?;
    if let Some(refusal) = classes.refused.get(internal) {
        classes.refused_lookups.count += 1;
        classes.refused_lookups.last.clone_from(refusal);
    }
    classes.read.get(internal).cloned().flatten()
}

/// Tells whether the JDK view provides class `internal` in place of a jar's: a class `jdk` has,
/// or without a JDK, any class of `java.*` and `javax.*`.
fn jdk_provides(jdk: Option<&Mutex<Jdk>>, internal: &str) -> bool {
    let Some(jdk) = jdk else { return internal.starts_with("java/") || internal.starts_with("javax/") };
    jdk.lock().unwrap_or_else(PoisonError::into_inner).has_class(internal)
}

/// Internal name `internal` with dots for its slashes.
fn dotted(internal: &str) -> String {
    internal.replace('/', ".")
}
