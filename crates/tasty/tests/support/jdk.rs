//! The universes of javalib's TASTy without a JDK and with JDK 21, and the classes both have.

use tasty::{Kind, SymbolId, Universe};
use testprograms::{JAVALIB_TASTY, NATIVE_LIBRARY, library};

/// Opens the library with the TASTy of javalib and the JDK's declarations, if it is fetched.
pub fn with_javalib() -> Option<Universe> {
    let jars = [&NATIVE_LIBRARY[..], &["jdk-declarations.jar"]].concat();
    Some(Universe::open(&library(&jars)?).unwrap())
}

/// Opens the library with the TASTy of javalib and JDK 21's class files, if both are there.
pub fn with_jdk_21() -> Option<Universe> {
    let mut u = with_javalib()?;
    let mut jdk = classfile::Jdk::of_release(21).ok()?;
    if !jdk.is_readable() {
        return None;
    }
    u.set_jdk(jdk);
    Some(u)
}

/// Finds class `name` of package `pkg`.
pub fn class(u: &mut Universe, pkg: &str, name: &str) -> SymbolId {
    let p = u.package(pkg).unwrap();
    let found = u.decl(p, name).unwrap().into_iter().find(|&c| u.symbol(c).kind == Kind::Class);
    found.unwrap_or_else(|| panic!("{pkg}.{name} not found"))
}

/// Lists the top-level javalib classes public in JDK 21, each with its package and name, of `u`
/// with JDK 21.
pub fn public_jdk_21_classes(u: &mut Universe) -> Vec<(String, String, SymbolId)> {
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
