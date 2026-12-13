use std::collections::BTreeSet;
use tasty::tags::{PRIVATE, PRIVATEqualified, PROTECTED, PROTECTEDqualified};
use tasty::{JavaSources, Kind, SymbolId, Universe};
use testprograms::{JAVALIB_TASTY, NATIVE_LIBRARY, library};

/// The library with the TASTy of javalib and the JDK's declarations, if it is fetched.
fn with_javalib() -> Option<Universe> {
    let jars = [&NATIVE_LIBRARY[..], &["jdk-declarations.jar"]].concat();
    Some(Universe::open(&library(&jars)?).unwrap())
}

#[test]
fn jdk_declarations_replace_javalib_members_of_their_names() {
    let Some(mut u) = with_javalib() else { return };
    let list = class(&mut u, "java.util", "List");
    let size = u.decl(list, "size").unwrap();
    let info = u.info(size[0]);
    assert_eq!((size.len(), u.show(info).as_str()), (1, "(): scala.Int"));
    let integer = class(&mut u, "java.lang", "Integer$");
    let ty = u.decl(integer, "TYPE").unwrap()[0];
    let info = u.info(ty);
    assert_eq!(u.show(info), "java.lang.Class[java.lang.Integer]");
    assert_eq!(u.decl(integer, "valueOf").unwrap().len(), 3);
    assert!(!u.decl(integer, "parseInt").unwrap().is_empty());
    assert!(u.package("jdk-declarations").is_none());
}

/// The members of `Object` the JDK's interfaces redeclare are members of javalib's, also without a
/// JDK: `Queue.hashCode` is `Collection`'s, as in TASTy and NIR dotty writes.
#[test]
fn jdk_interfaces_redeclare_object_members() {
    let Some(mut u) = with_javalib() else { return };
    let redeclared = [
        ("java.lang", "CharSequence", "toString", "java.lang.CharSequence"),
        ("java.lang", "ProcessHandle", "equals", "java.lang.ProcessHandle"),
        ("java.nio.file", "Path", "toString", "java.nio.file.Path"),
        ("java.security", "Principal", "hashCode", "java.security.Principal"),
        ("java.util", "ArrayList", "equals", "java.util.ArrayList"),
        ("java.util", "Comparator", "equals", "java.util.Comparator"),
        ("java.util", "List", "hashCode", "java.util.List"),
        ("java.util", "Map", "equals", "java.util.Map"),
        ("java.util", "Queue", "hashCode", "java.util.Collection"),
        ("java.util", "Set", "hashCode", "java.util.Set"),
    ];
    for (pkg, name, member, owner) in redeclared {
        let c = class(&mut u, pkg, name);
        let found = u.member(c, member);
        let owners: Vec<String> = found.iter().map(|&m| u.full_name(u.symbol(m).owner.unwrap())).collect();
        assert_eq!(owners, [owner], "{name}.{member}");
    }
}

fn class(u: &mut Universe, pkg: &str, name: &str) -> SymbolId {
    let p = u.package(pkg).unwrap();
    let found = u.decl(p, name).unwrap().into_iter().find(|&c| u.symbol(c).kind == Kind::Class);
    found.unwrap_or_else(|| panic!("{pkg}.{name} not found"))
}

#[test]
fn java_source_parameters_are_stable_symbols() {
    let Some(mut u) = with_javalib() else { return };
    u.use_java_classfiles(&[]).unwrap();
    let file =
        ("p/J.java".to_owned(), "package p; public class J { public int m(int a) { return a; } }".to_owned());
    u.use_java_sources(JavaSources::parse(&[file]).unwrap()).unwrap();
    let c = class(&mut u, "p", "J");
    let m = u.decls_named(c, "m")[0];
    let params = u.classfile_params(m);
    assert_eq!(params.len(), 1);
    assert_eq!(u.symbol(params[0]).name, "a");
    assert_eq!(u.classfile_params(m), params);
}

#[test]
fn java_source_class_named_as_a_package_is_refused() {
    let Some(mut u) = with_javalib() else { return };
    u.use_java_classfiles(&[]).unwrap();
    let file = ("scala/caps_1.java".to_owned(), "package scala; class caps {}".to_owned());
    let refused = u.use_java_sources(JavaSources::parse(&[file]).unwrap());
    assert_eq!(refused, Err("caps is already defined as package scala.caps (dotty's E161)".to_owned()));
}

#[test]
fn tasty_versions_before_3_4() {
    let Some(mut u) = with_javalib() else { return };
    let uint = class(&mut u, "scala.scalanative.unsigned", "UInt");
    let string = class(&mut u, "java.lang", "String");
    let list = class(&mut u, "scala.collection.immutable", "List");
    let max = u.decl(uint, "max").unwrap()[0];
    let split = u.decl(string, "split").unwrap()[0];
    let contains = u.member(list, "contains")[0];
    assert!(u.compiled_before_3_4(max));
    assert!(!u.compiled_before_3_4(split));
    assert!(!u.compiled_before_3_4(contains));
}

#[test]
fn jdk_classes_under_their_jdk_names() {
    let Some(mut u) = with_javalib() else { return };
    let string = class(&mut u, "java.lang", "String");
    assert_eq!(u.full_name(string), "java.lang.String");
    assert_eq!(class(&mut u, "java.lang", "_String"), string);
    assert!(!u.member(string, "length").is_empty());
    let object = class(&mut u, "java.lang", "Object");
    assert_eq!(u.full_name(object), "java.lang.Object");
    assert!(!u.member(object, "hashCode").is_empty());
    assert_eq!(u.member(object, "wait").len(), 3);
    let serializable = class(&mut u, "java.io", "Serializable");
    let some = class(&mut u, "scala", "Some");
    assert!(u.derives_from(some, serializable));
    let array_list = class(&mut u, "java.util", "ArrayList");
    let list = class(&mut u, "java.util", "List");
    assert!(u.derives_from(array_list, list));
}

#[test]
fn renamed_classes_are_referenced_in_their_jdk_package() {
    let Some(mut u) = with_javalib() else { return };
    let class = class(&mut u, "java.lang", "Class");
    let component = u.member(class, "getComponentType")[0];
    let info = u.info(component);
    assert_eq!(u.show(info), "(): Class[>: scala.Nothing <: <FromJavaObject>]");
}

#[test]
fn nested_javalib_classes_get_the_jdk_object_of_their_static_nested_classes() {
    let Some(mut plain) = with_javalib() else { return };
    let handles = class(&mut plain, "java.lang.invoke", "MethodHandles$");
    let kinds = |u: &mut Universe, found: Vec<SymbolId>| -> Vec<Kind> {
        found.iter().map(|&d| u.symbol(d).kind).collect()
    };
    let found = plain.decls_named(handles, "Lookup");
    assert_eq!(kinds(&mut plain, found), [Kind::Class]);
    let Some(mut u) = with_jdk_21() else { return };
    let handles = class(&mut u, "java.lang.invoke", "MethodHandles$");
    let found = u.decls_named(handles, "Lookup");
    assert_eq!(kinds(&mut u, found), [Kind::Class, Kind::Val]);
    let statics = class(&mut u, "java.lang.invoke", "MethodHandles$");
    let statics = u.decls_named(statics, "Lookup$");
    assert_eq!(statics.len(), 1);
    let option = u.decls_named(statics[0], "ClassOption");
    assert!(option.iter().any(|&d| u.symbol(d).kind == Kind::Class));
    assert!(!u.decls_named(statics[0], "PRIVATE").is_empty());
}

#[test]
fn nested_jdk_classes_are_members_of_the_module_class() {
    let Some(mut u) = with_jdk_21() else { return };
    let map = class(&mut u, "java.util.concurrent", "ConcurrentHashMap$");
    let new_key_set = u.decl(map, "newKeySet").unwrap()[0];
    let info = u.info(new_key_set);
    let result = "java.util.concurrent.this.ConcurrentHashMap$.KeySetView[<param 0>, java.lang.this.Boolean]";
    assert_eq!(u.show(info), format!("[K: >: Nothing <: <FromJavaObject>](): {result}"));
    let shown = "[K <: Object](): java.util.concurrent.ConcurrentHashMap.KeySetView[K, Boolean]";
    assert_eq!(u.show_user(info), shown);
}

#[test]
fn nested_jdk_classes_in_javalib_parents_are_members_of_the_module_class() {
    let Some(mut u) = with_jdk_21() else { return };
    let map = class(&mut u, "java.util", "AbstractMap$");
    let entry =
        u.decls_named(map, "SimpleEntry").into_iter().find(|&c| u.symbol(c).kind == Kind::Class).unwrap();
    let entry_params =
        "java.util.AbstractMap$.this.SimpleEntry.this.K, java.util.AbstractMap$.this.SimpleEntry.this.V";
    let parents =
        ["java.lang.Object", &format!("java.util.Map$.Entry[{entry_params}]"), "scala.package.Serializable"];
    assert_eq!(shown_parents(&mut u, entry), parents);
}

#[test]
fn extern_objects_are_marked() {
    let Some(mut u) = with_javalib() else { return };
    let net = u.package("java.net").unwrap();
    let ip = class(&mut u, "java.net", "ip$");
    assert!(u.symbol(ip).is_extern);
    assert!(u.decl(net, "ip").unwrap().into_iter().all(|s| u.symbol(s).is_extern));
    let string = class(&mut u, "java.lang", "String");
    assert!(!u.symbol(string).is_extern);
}

/// The library with the TASTy of javalib and JDK 21's class files, if both are there.
fn with_jdk_21() -> Option<Universe> {
    let mut u = with_javalib()?;
    let mut jdk = classfile::Jdk::of_release(21).ok()?;
    if !jdk.is_readable() {
        return None;
    }
    u.set_jdk(jdk);
    Some(u)
}

/// The top-level javalib classes public in JDK 21, each with its package and name, of `u` with
/// JDK 21.
fn public_jdk_21_classes(u: &mut Universe) -> Vec<(String, String, SymbolId)> {
    let jar = library(&[JAVALIB_TASTY]).unwrap().remove(0);
    let mut zip = zip::ZipArchive::new(std::fs::File::open(jar).unwrap()).unwrap();
    let names: Vec<String> =
        (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().unwrap().into_owned()).collect();
    let paths = names.iter().filter_map(|n| n.strip_suffix(".tasty")).filter(|n| !n.contains('$'));
    let mut classes = Vec::new();
    for path in paths {
        let (pkg, name) = path.rsplit_once('/').unwrap();
        let pkg = pkg.replace('/', ".");
        let Some(p) = u.package(&pkg) else { continue };
        let found =
            u.decl(p, name).unwrap_or_default().into_iter().find(|&c| u.symbol(c).kind == Kind::Class);
        let public =
            |u: &mut Universe, c| u.jdk_class_of(c).is_some_and(|i| i.access & classfile::ACC_PUBLIC != 0);
        if let Some(c) = found.filter(|&c| public(u, c)) {
            classes.push((pkg, name.to_owned(), c));
        }
    }
    classes
}

/// Without a JDK, each top-level javalib class public in JDK 21 is final as JDK 21's class file says.
#[test]
fn javalib_classes_are_final_as_in_jdk_21_without_a_jdk() {
    let (Some(mut plain), Some(mut u)) = (with_javalib(), with_jdk_21()) else { return };
    let classes = public_jdk_21_classes(&mut u);
    for (pkg, name, c) in &classes {
        let without = class(&mut plain, pkg, name);
        let is_final = u.is_class_final_as_in_jdk(*c);
        assert_eq!(plain.is_class_final_as_in_jdk(without), is_final, "{pkg}.{name}");
    }
    assert!(classes.len() > 500, "{}", classes.len());
}

/// The modifiers a public member has none of.
const RESTRICTED: [u8; 4] = [PRIVATE, PRIVATEqualified, PROTECTED, PROTECTEDqualified];

/// With JDK 21, each public instance method its class files declare in a top-level javalib class
/// public in it or a superclass, package-private ones as `AbstractStringBuilder` included, is a
/// public declaration of a base class of the class with the erasure of its descriptor.
#[test]
fn methods_of_javalib_classes_are_those_of_jdk_21() {
    let Some(mut u) = with_jdk_21() else { return };
    let mut missing = Vec::new();
    for (pkg, name, c) in public_jdk_21_classes(&mut u) {
        let mut declaring = Some(u.jdk_class_of(c).unwrap().name.clone());
        while let Some(info) = declaring.take().filter(|n| n != "java/lang/Object") {
            let info = u.jdk_class(&info).unwrap();
            for m in &info.methods {
                let hidden = classfile::ACC_STATIC | classfile::ACC_SYNTHETIC;
                if m.access & classfile::ACC_PUBLIC == 0 || m.access & hidden != 0 || m.name == "<init>" {
                    continue;
                }
                let erasure = tasty::descriptor_erasure(&m.descriptor).unwrap();
                let bases = u.linearization(c);
                let named: Vec<SymbolId> =
                    bases.into_iter().flat_map(|b| u.decls_named(b, m.name.as_str())).collect();
                let public =
                    named.into_iter().filter(|&s| !RESTRICTED.iter().any(|&t| u.symbol(s).flags.has(t)));
                let public: Vec<SymbolId> = public.filter(|&s| u.symbol(s).kind == Kind::Def).collect();
                if !public.into_iter().any(|s| u.erased_method(s) == erasure) {
                    missing.push(format!("{pkg}.{name}: {}.{}{}", info.name, m.name, m.descriptor));
                }
            }
            declaring = info.superclass.clone();
        }
    }
    assert_eq!(missing, Vec::<String>::new());
}

/// The top-level classes public in JDK 21 whose javalib classes declare parents of other base
/// classes than the JDK's class files.
const JAVALIB_PARENTS_DIFFER: [&str; 20] = [
    "java.lang.Module",
    "java.lang.Throwable",
    "java.lang._Enum",
    "java.lang.annotation._Retention",
    "java.lang.management.MemoryMXBean",
    "java.lang.management.MemoryManagerMXBean",
    "java.lang.management.OperatingSystemMXBean",
    "java.lang.management.RuntimeMXBean",
    "java.lang.management.ThreadMXBean",
    "java.lang.reflect.AccessibleObject",
    "java.lang.reflect.Executable",
    "java.security.AccessControlException",
    "java.util.Formatter",
    "java.util.HexFormat",
    "java.util.SplittableRandom",
    "java.util.WeakHashMap",
    "java.util.regex.Matcher",
    "java.util.zip.Deflater",
    "java.util.zip.Inflater",
    "java.util.zip.ZipFile",
];

/// The internal names of the classes every class derives from.
const ROOTS: [&str; 4] = ["java/lang/Object", "scala/Any", "scala/AnyRef", "scala/Matchable"];

/// With JDK 21, each top-level javalib class public in it has the base classes of its class file;
/// those of `JAVALIB_PARENTS_DIFFER` take the class file's parents, the others keep javalib's, a
/// nested JDK class `O.C` among them as a member of `O`'s module class.
#[test]
fn javalib_classes_have_the_base_classes_of_jdk_21() {
    let (Some(mut plain), Some(mut u)) = (with_javalib(), with_jdk_21()) else { return };
    plain.set_javalib_sources();
    let mut differ = Vec::new();
    for (pkg, name, c) in public_jdk_21_classes(&mut u) {
        let internal = u.jdk_class_of(c).unwrap().name.clone();
        assert_eq!(library_bases(&mut u, c), jdk_bases(&u, internal), "{pkg}.{name}");
        let without = class(&mut plain, &pkg, &name);
        let kept: Vec<String> = shown_parents(&mut u, c).iter().map(|p| p.replace("$.", ".")).collect();
        if kept != shown_parents(&mut plain, without) {
            differ.push(format!("{pkg}.{name}"));
        }
    }
    assert_eq!(differ, JAVALIB_PARENTS_DIFFER);
}

/// The classes of `JAVALIB_PARENTS_DIFFER` that take JDK 21's parents without a JDK.
const JDK_21_PARENTED: [&str; 6] = [
    "java.security.AccessControlException",
    "java.util.HexFormat",
    "java.util.WeakHashMap",
    "java.util.regex.Matcher",
    "java.util.zip.Deflater",
    "java.util.zip.Inflater",
];

/// The class of `JDK_21_PARENTED` that has base classes javalib's runtime class lacks.
const WITHOUT_INSTANCES: &str = "java.security.AccessControlException";

/// Without a JDK, the classes of `JDK_21_PARENTED` take JDK 21's parents, the others of
/// `JAVALIB_PARENTS_DIFFER` keep javalib's; javalib's runtime class of each taking them has
/// every base class of JDK 21's but `AccessControlException`, whose constructors are private.
#[test]
fn javalib_classes_take_jdk_21_parents_without_a_jdk_where_their_runtime_classes_have_them() {
    let (Some(mut plain), Some(mut declared), Some(mut u)) = (with_javalib(), with_javalib(), with_jdk_21())
    else {
        return;
    };
    declared.set_javalib_sources();
    let mut parented = Vec::new();
    for (pkg, name, c) in public_jdk_21_classes(&mut u) {
        if !JAVALIB_PARENTS_DIFFER.contains(&format!("{pkg}.{name}").as_str()) {
            continue;
        }
        let (without, javalib) = (class(&mut plain, &pkg, &name), class(&mut declared, &pkg, &name));
        let full = u.full_name(c);
        if shown_parents(&mut plain, without) == shown_parents(&mut declared, javalib) {
            continue;
        }
        assert_eq!(shown_parents(&mut plain, without), shown_parents(&mut u, c), "{full}");
        let runtime_bases = library_bases(&mut declared, javalib);
        if full == WITHOUT_INSTANCES {
            let inits = declared.decls_named(javalib, "<init>");
            assert!(!inits.is_empty() && inits.iter().all(|&i| declared.symbol(i).is_private()), "{full}");
        } else {
            assert!(library_bases(&mut u, c).is_subset(&runtime_bases), "{full}");
        }
        parented.push(full);
    }
    assert_eq!(parented, JDK_21_PARENTED);
}

fn shown_parents(u: &mut Universe, c: SymbolId) -> Vec<String> {
    u.parents(c).into_iter().map(|p| u.show(p)).collect()
}

/// The internal names of the base classes of class `c`, as JDK class names where it has them.
fn library_bases(u: &mut Universe, c: SymbolId) -> BTreeSet<String> {
    let bases = u.linearization(c).into_iter().skip(1);
    let names: Vec<String> = bases
        .map(|b| u.jdk_class_of(b).map_or_else(|| u.full_name(b).replace('.', "/"), |i| i.name.clone()))
        .collect();
    names.into_iter().filter(|n| !ROOTS.contains(&n.as_str())).collect()
}

/// The internal names of the base classes of the JDK class of internal name `internal`.
fn jdk_bases(u: &Universe, internal: String) -> BTreeSet<String> {
    let mut bases = BTreeSet::new();
    let mut todo = vec![internal];
    while let Some(info) = todo.pop().and_then(|n| u.jdk_class(&n)) {
        for p in info.superclass.iter().chain(&info.interfaces) {
            if !ROOTS.contains(&p.as_str()) && bases.insert(p.clone()) {
                todo.push(p.clone());
            }
        }
    }
    bases
}
