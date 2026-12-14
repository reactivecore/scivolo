//! The members of javalib's JDK classes as a program without a JDK sees them, against JDK 21's
//! class files.

mod support;

use support::jdk::{class, public_jdk_21_classes, with_javalib, with_jdk_21};
use tasty::tags::{PRIVATE, PRIVATEqualified, PROTECTED, PROTECTEDqualified};
use tasty::{Kind, SymbolId, Universe};
use testprograms::{NATIVE_LIBRARY, library};

/// The methods whose types differ from the JDK's though their erasures are the same: those of the
/// buffers, which javalib types by a type member, and wildcards `? >: Object` of `Properties`.
const TYPES_DIFFER: [&str; 14] = [
    "java.nio.Buffer.array",
    "java.nio.ByteBuffer.put",
    "java.nio.CharBuffer.put",
    "java.nio.DoubleBuffer.put",
    "java.nio.FloatBuffer.put",
    "java.nio.IntBuffer.put",
    "java.nio.LongBuffer.put",
    "java.nio.ShortBuffer.put",
    "java.util.Properties.compute",
    "java.util.Properties.computeIfAbsent",
    "java.util.Properties.computeIfPresent",
    "java.util.Properties.forEach",
    "java.util.Properties.merge",
    "java.util.Properties.replaceAll",
];

/// The members the JDK's declarations replace in `Comparator` stay at the place of javalib's, so
/// that a class gets its forwarders in the order dotty gives them.
#[test]
fn replaced_members_keep_their_place() {
    let Some(mut u) = with_javalib() else { return };
    let comparator = class(&mut u, "java.util", "Comparator");
    let defs = u.symbol(comparator).decls.iter().filter(|&&d| u.symbol(d).kind == Kind::Def);
    let names: Vec<&str> =
        defs.map(|&d| u.symbol(d).name.as_str()).filter(|n| n.starts_with("thenComparing")).collect();
    let expected = ["thenComparing", "thenComparing", "thenComparing", "thenComparingInt"];
    assert_eq!(names[..4], expected);
}

/// Each method without a JDK of a class public in JDK 21 has the type of the JDK's method of its
/// erasure, spelling aside: `Stream.of[T](values: T*)`, `new ArrayList[E](c: Collection[? <: E])`.
#[test]
fn methods_of_javalib_classes_have_the_types_of_jdk_21_without_a_jdk() {
    let (Some(mut plain), Some(mut u)) = (with_javalib(), with_jdk_21()) else { return };
    let mut differ = Vec::new();
    for (pkg, name, _) in public_jdk_21_classes(&mut u) {
        for name in [name.clone(), format!("{name}$")] {
            let (Some(ours), Some(theirs)) = (find(&mut plain, &pkg, &name), find(&mut u, &pkg, &name))
            else {
                continue;
            };
            for method in names(&plain, ours, Kind::Def) {
                let jdk = methods(&mut u, theirs, &method);
                for (erasure, ty) in methods(&mut plain, ours, &method) {
                    let declared = jdk.iter().find(|(e, _)| *e == erasure);
                    if let Some((_, expected)) = declared.filter(|(_, t)| *t != ty) {
                        differ.push(format!("{pkg}.{name}.{method}: {ty}, the JDK's {expected}"));
                    }
                }
            }
        }
    }
    let known = |d: &String| TYPES_DIFFER.iter().any(|k| d.starts_with(&format!("{k}:")));
    let (_, unknown): (Vec<String>, Vec<String>) = differ.into_iter().partition(known);
    assert!(unknown.is_empty(), "{}", unknown.join("\n"));
}

/// The JDK's declarations, which replace javalib's overloads and constructors of their names and
/// the members of private objects, lose no method, constructor or field that javalib and JDK 21
/// have: `new Thread(group, name)`.
#[test]
fn declarations_keep_the_members_javalib_shares_with_jdk_21() {
    let (Some(mut plain), Some(mut u)) = (with_javalib(), with_jdk_21()) else { return };
    let mut javalib = Universe::open(&library(&NATIVE_LIBRARY).unwrap()).unwrap();
    let mut lost = Vec::new();
    for (pkg, name, _) in public_jdk_21_classes(&mut u) {
        for name in [name.clone(), format!("{name}$")] {
            let (Some(undeclared), Some(ours), Some(theirs)) =
                (find(&mut javalib, &pkg, &name), find(&mut plain, &pkg, &name), find(&mut u, &pkg, &name))
            else {
                continue;
            };
            for field in names(&javalib, undeclared, Kind::Val) {
                if plain.decls_named(ours, &field).is_empty() && !u.decls_named(theirs, &field).is_empty() {
                    lost.push(format!("{pkg}.{name}.{field}"));
                }
            }
            for method in names(&javalib, undeclared, Kind::Def) {
                let kept = erasures(&mut plain, ours, &method);
                let jdk = erasures(&mut u, theirs, &method);
                let shared =
                    erasures(&mut javalib, undeclared, &method).into_iter().filter(|e| jdk.contains(e));
                lost.extend(
                    shared.filter(|e| !kept.contains(e)).map(|e| format!("{pkg}.{name}.{method}{e}")),
                );
            }
        }
    }
    assert!(lost.is_empty(), "{}", lost.join("\n"));
}

/// Without a JDK, the objects of classes public in JDK 21 are public, and those javalib declares
/// private have the JDK's statics only.
#[test]
fn objects_of_jdk_21_classes_are_public_without_a_jdk() {
    let (Some(mut plain), Some(mut u)) = (with_javalib(), with_jdk_21()) else { return };
    let mut private = Vec::new();
    for (pkg, name, _) in public_jdk_21_classes(&mut u) {
        let object = find(&mut plain, &pkg, &format!("{name}$"));
        private.extend(object.filter(|&o| is_private(&plain, o)).map(|_| format!("{pkg}.{name}")));
    }
    assert_eq!(private, Vec::<String>::new());

    let tree_map = class(&mut plain, "java.util", "TreeMap$");
    assert!(plain.decls_named(tree_map, "checkModCount").is_empty());
    let bit_set = class(&mut plain, "java.util", "BitSet$");
    assert_eq!(plain.decls_named(bit_set, "valueOf").len(), 4);
}

/// Without a JDK, no field of a class public in JDK 21 is a method, which would have an empty
/// clause and be no stable prefix: `import System.out.println`.
#[test]
fn fields_of_jdk_21_classes_are_values_without_a_jdk() {
    let (Some(mut plain), Some(mut u)) = (with_javalib(), with_jdk_21()) else { return };
    let mut methods = Vec::new();
    for (pkg, name, _) in public_jdk_21_classes(&mut u) {
        for name in [name.clone(), format!("{name}$")] {
            let (Some(ours), Some(theirs)) = (find(&mut plain, &pkg, &name), find(&mut u, &pkg, &name))
            else {
                continue;
            };
            for method in names(&plain, ours, Kind::Def) {
                let jdk = u.decls_named(theirs, &method);
                if !jdk.is_empty() && jdk.iter().all(|&d| u.symbol(d).kind == Kind::Val) {
                    methods.push(format!("{pkg}.{name}.{method}"));
                }
            }
        }
    }
    assert_eq!(methods, Vec::<String>::new());
}

/// The class `name` of package `pkg`, also an object's, if there is one.
fn find(u: &mut Universe, pkg: &str, name: &str) -> Option<SymbolId> {
    let p = u.package(pkg)?;
    u.decls_named(p, name).into_iter().find(|&c| u.symbol(c).kind == Kind::Class)
}

fn is_private(u: &Universe, s: SymbolId) -> bool {
    u.symbol(s).flags.has(PRIVATE) || u.symbol(s).flags.has(PRIVATEqualified)
}

/// The names of the members of kind `kind` class `c` declares.
fn names(u: &Universe, c: SymbolId, kind: Kind) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for &d in &u.symbol(c).decls {
        let s = u.symbol(d);
        if s.kind == kind && !names.contains(&s.name) {
            names.push(s.name.clone());
        }
    }
    names
}

/// The erasure of each public method of class `c` named `name`.
fn erasures(u: &mut Universe, c: SymbolId, name: &str) -> Vec<String> {
    methods(u, c, name).into_iter().map(|(erasure, _)| erasure).collect()
}

/// The erasure of each public method of class `c` named `name` and its type as `spelled`.
fn methods(u: &mut Universe, c: SymbolId, name: &str) -> Vec<(String, String)> {
    let found = u.decls_named(c, name);
    let restricted = |s: SymbolId| {
        is_private(u, s) || [PROTECTED, PROTECTEDqualified].iter().any(|&t| u.symbol(s).flags.has(t))
    };
    let found: Vec<SymbolId> =
        found.into_iter().filter(|&m| u.symbol(m).kind == Kind::Def && !restricted(m)).collect();
    let class_params: Vec<String> = u.type_params(c).into_iter().map(|p| u.symbol(p).name.clone()).collect();
    let mut out = Vec::new();
    for m in found {
        let info = u.info(m);
        let (params, result) = u.erased_method(m);
        let shown = u.show_user(info);
        let constructor = u.is_constructor(m);
        let shown = if constructor { shown.rsplit_once("):").map_or("", |(p, _)| p) } else { &shown };
        let result = if constructor { String::new() } else { format!("{result:?}") };
        out.push((format!("{params:?}{result}"), spelled(shown, &class_params)));
    }
    out
}

/// Type `shown` in the one spelling for javalib's and the JDK's: `Object` for `Any`, no bound
/// `Object`, `Array[T]` for `Array[Object & T]`, and type parameters by their positions, those of
/// the class `class_params`.
fn spelled(shown: &str, class_params: &[String]) -> String {
    let shown =
        shown.replace("_Comparable", "Comparable").replace("_Enum", "Enum").replace("AnyRef", "Object");
    let shown = shown.replace("Object & ", "").replace(" <: Object", "");
    let params: Vec<String> = header(&shown);
    let mut out = String::new();
    for word in shown.split_inclusive(|c: char| !c.is_alphanumeric() && c != '_' && c != '$' && c != '.') {
        let name = word.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '$');
        let position = |names: &[String]| names.iter().position(|p| p == name);
        match (position(&params), position(class_params)) {
            (Some(i), _) => out += &format!("P{i}"),
            (None, Some(i)) => out += &format!("C{i}"),
            (None, None) if name == "Any" => out += "Object",
            _ => out += name,
        }
        out += &word[name.len()..];
    }
    out
}

/// The names of the type parameters method type `shown` starts with: `T` and `U` of
/// `[T, U <: Comparable[U]](x: T): U`.
fn header(shown: &str) -> Vec<String> {
    let Some(rest) = shown.strip_prefix('[') else { return Vec::new() };
    let (mut depth, mut names, mut start) = (0, Vec::new(), Some(0));
    for (i, c) in rest.char_indices() {
        if let Some(s) = start
            && !c.is_alphanumeric()
            && i > s
        {
            names.push(rest[s..i].trim().to_owned());
            start = None;
        }
        match c {
            '[' => depth += 1,
            ']' if depth == 0 => break,
            ']' => depth -= 1,
            ',' if depth == 0 => start = Some(i + 2),
            _ => {}
        }
    }
    names
}
