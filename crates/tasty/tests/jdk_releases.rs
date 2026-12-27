//! The Java releases of javalib's API (`NEWER_API`) against the JDK's `lib/ct.sym`.

mod support;

use classfile::{ACC_PROTECTED, ACC_PUBLIC, Jdk, MemberInfo};
use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use support::jdk::{class, public_jdk_21_classes, public_jdk_classes, with_javalib, with_jdk};
use tasty::tags::PRIVATE;
use tasty::{Erased, Kind, NEWER_API, NEWER_PARENTS, NewerApi, SymbolId, Universe};

/// The Java releases `-java-output-version` accepts.
const RELEASES: RangeInclusive<u16> = 17..=26;

/// The oldest JDK whose class files the table is checked against.
const OLDEST_JDK: u16 = 21;

/// A row of `NEWER_API`: its owner, name, descriptor and release.
type Row = (String, String, String, u16);

/// The JDK's classes as of each release from 17 to the JDK's own.
struct Releases(Vec<(u16, Jdk)>);

impl Releases {
    fn open() -> Releases {
        Releases(RELEASES.map_while(|r| Some((r, Jdk::of_release(r).ok()?))).collect())
    }

    /// Finds the first release `find` finds something in and that, none if it is the oldest one.
    fn since<T>(&mut self, find: impl Fn(&mut Jdk) -> Option<T>) -> Option<(u16, T)> {
        let first = self.0.iter_mut().find_map(|(r, jdk)| Some((*r, find(jdk)?)))?;
        Some(first).filter(|&(r, _)| r > *RELEASES.start())
    }
}

/// The descriptor of member `name` of class `internal` or a base class, of a method with the
/// parameters `params`.
fn descriptor(jdk: &mut Jdk, internal: &str, name: &str, params: Option<&[Erased]>) -> Option<String> {
    let stands_for = |m: &&MemberInfo| {
        let erased = tasty::descriptor_erasure(&m.descriptor);
        let visible = m.access & (ACC_PUBLIC | ACC_PROTECTED) != 0;
        m.name == name && visible && erased.as_ref().map(|(ps, _)| &ps[..]) == params
    };
    let mut todo = vec![internal.to_owned()];
    while let Some(c) = todo.pop() {
        let Some(info) = jdk.class(&c).cloned() else { continue };
        if let Some(m) = info.fields.iter().chain(&info.methods).find(stands_for) {
            return Some(m.descriptor.clone());
        }
        if name != "<init>" {
            todo.extend(info.superclass.iter().chain(&info.interfaces).cloned());
        }
    }
    None
}

/// Lists javalib's declarations of API newer than Java 17 in class `c`, an object's class or not,
/// that stands for JDK class `internal`, and in the base classes of `c` no JDK has.
fn newer_members(u: &mut Universe, releases: &mut Releases, c: SymbolId, internal: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    for owner in u.linearization(c) {
        let owner_name = u.full_name(owner);
        let jdk_name = owner_name.replace("$.", "$").replace('.', "/");
        let jdk_name = jdk_name.strip_suffix('$').unwrap_or(&jdk_name);
        if owner != c && releases.0.iter_mut().any(|(_, jdk)| jdk.has_class(jdk_name)) {
            continue;
        }
        for m in u.symbol(owner).decls.clone() {
            let s = u.symbol(m);
            if !matches!(s.kind, Kind::Def | Kind::Val) || s.flags.has(PRIVATE) {
                continue;
            }
            let (name, method) = (s.name.clone(), s.kind == Kind::Def);
            let params = method.then(|| u.erased_method(m).0);
            let found = releases.since(|jdk| descriptor(jdk, internal, &name, params.as_deref()));
            rows.extend(found.map(|(since, declared)| (owner_name.clone(), name, declared, since)));
        }
    }
    rows
}

/// Lists the classes and objects' classes nested in `c` that stand for public classes nested in
/// JDK class `internal`, each with the internal name of its JDK class.
fn nested(u: &mut Universe, releases: &mut Releases, c: SymbolId, internal: &str) -> Vec<(SymbolId, String)> {
    let newest = releases.0.last_mut().and_then(|(_, jdk)| jdk.class(internal).cloned()).unwrap();
    let mut classes = Vec::new();
    for n in newest.inner_classes.iter().filter(|n| n.outer.as_deref() == Some(internal)) {
        let Some(name) = n.name.as_deref().filter(|_| n.flags & ACC_PUBLIC != 0) else { continue };
        for name in [name.to_owned(), format!("{name}$")] {
            let found = u.decls_named(c, &name).into_iter().find(|&d| u.symbol(d).kind == Kind::Class);
            classes.extend(found.map(|d| (d, n.inner.clone())));
        }
    }
    classes
}

/// Whether JDK class `internal` derives from `base`, another one.
fn derives_from(jdk: &mut Jdk, internal: &str, base: &str) -> bool {
    let mut todo = vec![internal.to_owned()];
    while let Some(c) = todo.pop() {
        let Some(info) = jdk.class(&c).cloned() else { continue };
        let parents: Vec<String> = info.superclass.iter().chain(&info.interfaces).cloned().collect();
        if parents.iter().any(|p| p == base) {
            return true;
        }
        todo.extend(parents);
    }
    false
}

/// Each parent of javalib's public JDK classes that Java 17 has but not as a base class of that
/// class, and a later release as one, is in `NEWER_PARENTS` with the first release that has it so.
#[test]
fn newer_parents_lists_the_parents_of_javalib_java_17_lacks() {
    let mut releases = Releases::open();
    let own = releases.0.last().map(|&(release, _)| release).filter(|&r| r >= OLDEST_JDK);
    let Some(own) = own else { return };
    let (Some(mut plain), Some(mut u)) = (with_javalib(), with_jdk(own)) else { return };
    let mut rows = Vec::new();
    for (pkg, name, c) in public_jdk_21_classes(&mut u) {
        let internal = u.jdk_class_of(c).unwrap().name.clone();
        let c = class(&mut plain, &pkg, &name);
        if releases.since(|jdk| jdk.has_class(&internal).then_some(())).is_some() {
            continue;
        }
        for p in plain.parents(c) {
            let Some(parent) = plain.class_symbol(p).map(|p| plain.full_name(p)) else { continue };
            let base = parent.replace('.', "/");
            if releases.0[0].1.has_class(&base)
                && let Some((since, ())) =
                    releases.since(|jdk| derives_from(jdk, &internal, &base).then_some(()))
            {
                rows.push((plain.full_name(c), parent, since));
            }
        }
    }
    rows.sort();
    let listed: Vec<_> = NEWER_PARENTS
        .iter()
        .filter(|&&(_, _, since)| since <= own)
        .map(|&(c, p, since)| (c.to_owned(), p.to_owned(), since))
        .collect();
    assert_eq!(listed, rows);
}

/// Each class and member of javalib's public JDK classes that Java 17 lacks and a later release
/// has is in `NEWER_API` with the first release that has it.
#[test]
fn newer_api_lists_the_api_of_javalib_java_17_lacks() {
    let mut releases = Releases::open();
    let own = releases.0.last().map(|&(release, _)| release).filter(|&r| r >= OLDEST_JDK);
    let Some(own) = own else { return };
    let (Some(mut plain), Some(mut u)) = (with_javalib(), with_jdk(own)) else { return };
    let mut todo: Vec<(SymbolId, String)> = Vec::new();
    for (pkg, name, c) in public_jdk_classes(&mut u) {
        todo.push((class(&mut plain, &pkg, &name), u.jdk_class_of(c).unwrap().name.clone()));
    }

    let mut rows: BTreeSet<Row> = BTreeSet::new();
    while let Some((c, internal)) = todo.pop() {
        if let Some((since, ())) = releases.since(|jdk| jdk.has_class(&internal).then_some(())) {
            let full = plain.full_name(c);
            let full = full.strip_suffix('$').unwrap_or(&full);
            rows.insert((full.to_owned(), String::new(), String::new(), since));
            continue;
        }
        rows.extend(newer_members(&mut plain, &mut releases, c, &internal));
        todo.extend(nested(&mut plain, &mut releases, c, &internal));
    }

    let listed: BTreeSet<Row> = NEWER_API
        .iter()
        .filter(|r| r.since <= own)
        .map(|r| (r.owner.to_owned(), r.name.to_owned(), r.descriptor.to_owned(), r.since))
        .collect();
    let rendered: Vec<String> =
        rows.iter().map(|(o, n, d, since)| format!("    api({o:?}, {n:?}, {d:?}, {since}),")).collect();
    assert!(rows == listed, "NEWER_API is to be\n{}", rendered.join("\n"));
    let key = |r: &NewerApi| (r.owner, r.name, r.descriptor);
    assert!(NEWER_API.windows(2).all(|w| key(&w[0]) < key(&w[1])), "sorted");
}

/// Under Java 17 the newer declarations of a class are not found, the others and its type
/// parameters are, also of a class Java 17 lacks.
#[test]
fn api_newer_than_the_java_release_is_not_found() {
    let Some(mut u) = with_javalib() else { return };
    u.set_java_release(Some(17));
    let counts = [
        ("java.util", "List", "getFirst", 0),
        ("java.util", "List", "get", 1),
        ("java.util", "SequencedCollection", "reversed", 0),
        ("java.util", "SequencedCollection", "E", 1),
        ("java.lang", "Thread$", "ofVirtual", 0),
        ("java.lang", "Thread$", "Builder", 0),
        ("java.lang", "Thread$", "State", 1),
    ];
    for (pkg, name, member, count) in counts {
        let c = class(&mut u, pkg, name);
        let found = u.decls_named(c, member);
        assert_eq!(found.iter().filter(|&&d| !u.is_module(d)).count(), count, "{name}.{member}");
    }
    let sequenced = class(&mut u, "java.util", "SequencedCollection");
    let list = class(&mut u, "java.util", "List");
    assert!(u.jdk_lacks_class(sequenced) && !u.jdk_lacks_class(list) && u.derives_from(list, sequenced));
    let (executor, closeable) = (
        class(&mut u, "java.util.concurrent", "ExecutorService"),
        class(&mut u, "java.lang", "AutoCloseable"),
    );
    assert!(!u.derives_from(executor, closeable));
}
