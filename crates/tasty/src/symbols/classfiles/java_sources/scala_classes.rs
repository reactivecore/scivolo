//! The Scala classes a Java source names by internal name: `p/C`, a member class `p/C$D` of a
//! class or object, and an object's class `p/O$` (dotty's `typedIdent` and `typedSelect` in Java
//! units), a qualifier tried as a class, then as an object.

use super::super::classpath::java_class;
use super::resolve::supertypes;
use crate::symbols::{Kind, SymbolId, Universe};
use crate::types::{Type, TypeId};
use classfile::ClassInfo;
use std::rc::Rc;
use std::sync::Arc;

/// A class or object a Scala source of the run writes in another one: its name, an object's
/// without the `$` of its class, whether it is an object, and those written in it.
#[derive(Clone, Debug)]
pub struct NestedClass {
    pub name: String,
    pub object: bool,
    pub nested: Rc<[NestedClass]>,
}

/// A Scala class found by name: the innermost symbol entered on the way to it, the classes and
/// objects from there to it, whose symbols are not entered yet, and those written in it.
pub struct ScalaClass {
    symbol: SymbolId,
    path: Vec<NestedClass>,
    nested: Rc<[NestedClass]>,
}

impl ScalaClass {
    /// Determines the class's symbol, if it is entered.
    pub fn symbol(&self) -> Option<SymbolId> {
        self.path.is_empty().then_some(self.symbol)
    }
}

impl Universe {
    /// Records the classes and objects `nested` written in the top-level class `class` of a Scala
    /// source, which a Java source of the run may name before `class` is completed.
    pub fn record_nested_classes(&mut self, class: SymbolId, nested: Rc<[NestedClass]>) {
        self.loaders.nested_classes.insert(class, nested);
    }

    /// Records `parent` as a parent written of class `class`, whose parents are not entered yet,
    /// but whose inherited member classes a Java source may name.
    pub fn record_written_parent(&mut self, class: SymbolId, parent: SymbolId) {
        let mut parents = self.loaders.written_parents.get(&class).cloned().unwrap_or_default();
        parents.push(parent);
        self.loaders.written_parents.insert(class, parents);
    }

    /// Determines the Scala classes the classes of the run's Java sources extend or implement,
    /// whose own parents the names in those sources may need: `In` in `class J extends Mid` for
    /// `class Mid extends Base` and `class Base { class In }`. A class in an object whose members
    /// are not entered yet is stood for by that object's class.
    pub fn scala_parents_of_java_sources(&mut self) -> Vec<SymbolId> {
        let Some(sources) = self.java_sources() else { return Vec::new() };
        let mut parents = Vec::new();
        for class in sources.classes() {
            for parent in supertypes(self, &sources, &class.internal) {
                parents.extend(scala_class(self, &parent).map(|c| c.symbol));
            }
        }
        parents
    }
}

/// Determines whether a jar holds Java class `internal` and no Scala class hides it: a class or
/// object `O` of the run hides the jars' class `O` and its member classes, as dotty enters an absent
/// companion beside it (`Namer.addAbsentCompanions`).
pub fn in_jars(u: &mut Universe, internal: &str) -> bool {
    if !u.loaders.java_classes.as_ref().is_some_and(|c| c.in_jars(internal)) {
        return false;
    }
    let (package, simple) = internal.rsplit_once('/').unwrap_or(("", internal));
    let top = simple.split('$').next().unwrap_or(simple);
    u.package(&package.replace('/', ".")).is_none_or(|p| !u.has_scala_class(p, top))
}

/// Reads Java class `internal` of a Java source, the jars unless hidden (`in_jars`), or the JDK.
pub fn java_class_named(u: &mut Universe, internal: &str) -> Option<Arc<ClassInfo>> {
    let in_sources = u.loaders.java_classes.as_ref().is_some_and(|c| c.in_sources(internal));
    let class = if in_sources || in_jars(u, internal) { java_class(u, internal) } else { None };
    class.or_else(|| u.jdk_class(internal))
}

/// The internal names of the parents of Scala class `internal`, those written while they are not
/// entered yet; none if the universe lacks it or its members or parents are not known yet.
pub fn scala_supertypes(u: &mut Universe, internal: &str) -> Vec<String> {
    let Some(class) = scala_class(u, internal).and_then(|c| c.symbol()) else { return Vec::new() };
    let parents = u.parents(class);
    let classes: Vec<SymbolId> = match parents.is_empty() {
        true => u.loaders.written_parents.get(&class).cloned().unwrap_or_default(),
        false => parents.into_iter().filter_map(|p| u.class_symbol(p)).collect(),
    };
    classes.into_iter().map(|c| u.binary_name(c).replace('.', "/")).collect()
}

/// The Scala class of internal name `internal`, if the universe has one or a Scala source writes
/// it: a package's class, then member classes of the classes or objects named by the parts
/// between `$`, a trailing `$` naming an object's class; none, without looking it up, if its
/// top-level class is a Java class of a jar, a Java source or the JDK.
pub fn scala_class(u: &mut Universe, internal: &str) -> Option<ScalaClass> {
    let (package, simple) = internal.rsplit_once('/').unwrap_or(("", internal));
    let parts: Vec<&str> = simple.split('$').collect();
    let top = internal.split('$').next().unwrap_or(internal);
    let in_sources = u.loaders.java_classes.as_ref().is_some_and(|c| c.in_sources(top));
    if in_sources || in_jars(u, top) || u.jdk_class(top).is_some() {
        return None;
    }
    let package = u.package(&package.replace('/', "."))?;
    let package = ScalaClass { symbol: package, path: Vec::new(), nested: Rc::default() };
    member(u, &package, &parts)
}

/// The class `parts` names in `owner`: `[C]` a class, `[O, ""]` an object's class, `[C, rest..]`
/// a member of class `C` or else of object `C`; a name `C` is also several parts joined by `$`,
/// as `T$z` of `class T$z`, the fewest first.
fn member(u: &mut Universe, owner: &ScalaClass, parts: &[&str]) -> Option<ScalaClass> {
    if parts.first().is_none_or(|p| p.is_empty()) {
        return None;
    }
    (1..=parts.len()).find_map(|n| {
        let name = parts[..n].join("$");
        match &parts[n..] {
            [] => class(u, owner, &name, false),
            [""] => class(u, owner, &name, true),
            rest => [false, true].into_iter().find_map(|object| {
                let c = class(u, owner, &name, object)?;
                member(u, &c, rest)
            }),
        }
    })
}

/// The class `name` of `owner`, or with `object` the class of its object `name`: its symbol, else
/// the one written in `owner`.
fn class(u: &mut Universe, owner: &ScalaClass, name: &str, object: bool) -> Option<ScalaClass> {
    let written = owner.nested.iter().find(|n| n.name == name && n.object == object);
    let entered = owner.symbol().and_then(|o| entered_class(u, o, name, object));
    if let Some(symbol) = entered {
        let recorded = u.loaders.nested_classes.get(&symbol).cloned();
        let nested = recorded.or_else(|| written.map(|w| w.nested.clone())).unwrap_or_default();
        return Some(ScalaClass { symbol, path: Vec::new(), nested });
    }
    let written = written?;
    let path = owner.path.iter().chain([written]).cloned().collect();
    Some(ScalaClass { symbol: owner.symbol, path, nested: written.nested.clone() })
}

/// The symbol of class `name` entered in `owner`, or with `object` of the class of its object
/// `name`.
fn entered_class(u: &mut Universe, owner: SymbolId, name: &str, object: bool) -> Option<SymbolId> {
    let name = if object { format!("{name}$") } else { name.to_owned() };
    let decls = u.decls_named(owner, name.as_str());
    decls.into_iter().find(|&d| u.symbol(d).kind == Kind::Class && u.is_module_class(d) == object)
}

/// A reference to Scala class `class` as a Java source names it: through its package's `this`,
/// a member of an object through the object, of a class by projection (`C#D`).
pub fn scala_class_ref(u: &mut Universe, class: &ScalaClass) -> TypeId {
    let Some((last, outer)) = class.path.split_last() else { return symbol_ref(u, class.symbol) };
    let mut prefix = prefix(u, class.symbol);
    for c in outer {
        let name = u.types.intern_name(&c.name);
        let member = if c.object { Type::TermRef(prefix, name) } else { Type::TypeRef(prefix, name) };
        prefix = u.types.intern(member);
    }
    let name = if last.object { format!("{}$", last.name) } else { last.name.clone() };
    let name = u.types.intern_name(&name);
    u.types.intern(Type::TypeRef(prefix, name))
}

/// The reference `scala_class_ref` gives the class of symbol `class`.
fn symbol_ref(u: &mut Universe, class: SymbolId) -> TypeId {
    let owner = u.symbol(class).owner.expect("a class has an owner");
    let prefix = prefix(u, owner);
    let name = u.symbol(class).name.clone();
    let name = u.types.intern_name(&name);
    u.types.intern(Type::TypeRef(prefix, name))
}

/// The prefix of the members of `owner`: a package's `this`, an object's reference, a class's
/// type.
fn prefix(u: &mut Universe, owner: SymbolId) -> TypeId {
    if u.symbol(owner).kind == Kind::Package {
        let package = u.types.intern(Type::Package(owner));
        return u.types.intern(Type::This(package));
    }
    if !u.is_module_class(owner) {
        return symbol_ref(u, owner);
    }
    let outer = u.symbol(owner).owner.expect("an object's class has an owner");
    let outer = prefix(u, outer);
    let object = u.symbol(owner).name.trim_end_matches('$').to_owned();
    let object = u.types.intern_name(&object);
    u.types.intern(Type::TermRef(outer, object))
}
