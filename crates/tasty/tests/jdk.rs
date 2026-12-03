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
fn extern_objects_are_marked() {
    let Some(mut u) = with_javalib() else { return };
    let net = u.package("java.net").unwrap();
    let ip = class(&mut u, "java.net", "ip$");
    assert!(u.symbol(ip).is_extern);
    assert!(u.decl(net, "ip").unwrap().into_iter().all(|s| u.symbol(s).is_extern));
    let string = class(&mut u, "java.lang", "String");
    assert!(!u.symbol(string).is_extern);
}

/// Without a JDK, each top-level javalib class public in JDK 21 is final as JDK 21's class file says.
#[test]
fn javalib_classes_are_final_as_in_jdk_21_without_a_jdk() {
    let (Some(mut plain), Some(mut u)) = (with_javalib(), with_javalib()) else { return };
    let Ok(mut jdk) = classfile::Jdk::of_release(21) else { return };
    if !jdk.is_readable() {
        return;
    }
    u.set_jdk(jdk);
    let jar = library(&[JAVALIB_TASTY]).unwrap().remove(0);
    let mut zip = zip::ZipArchive::new(std::fs::File::open(jar).unwrap()).unwrap();
    let names: Vec<String> =
        (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().unwrap().into_owned()).collect();
    let classes = names.iter().filter_map(|n| n.strip_suffix(".tasty")).filter(|n| !n.contains('$'));
    let mut checked = 0;
    for path in classes {
        let (pkg, name) = path.rsplit_once('/').unwrap();
        let pkg = pkg.replace('/', ".");
        let Some(p) = u.package(&pkg) else { continue };
        let found =
            u.decl(p, name).unwrap_or_default().into_iter().find(|&c| u.symbol(c).kind == Kind::Class);
        let Some(c) =
            found.filter(|&c| u.jdk_class_of(c).is_some_and(|i| i.access & classfile::ACC_PUBLIC != 0))
        else {
            continue;
        };
        let without = class(&mut plain, &pkg, name);
        let is_final = u.is_class_final_as_in_jdk(c);
        assert_eq!(plain.is_class_final_as_in_jdk(without), is_final, "{pkg}.{name}");
        checked += 1;
    }
    assert!(checked > 500, "{checked}");
}
