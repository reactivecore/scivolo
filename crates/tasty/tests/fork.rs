use std::path::Path;
use tasty::{Flags, Kind, Symbol, SymbolId, Type, TypeId, Universe};

fn stdlib() -> Option<Universe> {
    let jar = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref/libs/scala-library-3.9.0.jar");
    if !jar.exists() {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", jar.display());
        return None;
    }
    Some(Universe::open(&[jar]).unwrap())
}

fn class(u: &mut Universe, pkg: &str, name: &str) -> SymbolId {
    let p = u.package(pkg).unwrap();
    u.decl(p, name).unwrap().into_iter().find(|&c| u.symbol(c).kind == Kind::Class).unwrap()
}

fn symbol(name: &str, kind: Kind, owner: SymbolId) -> Symbol {
    Symbol {
        name: name.into(),
        kind,
        owner: Some(owner),
        flags: Flags::default(),
        target: None,
        is_extern: false,
        derived: false,
        decls: Vec::new(),
        tree: None,
    }
}

fn sym_type(u: &mut Universe, s: SymbolId) -> TypeId {
    u.intern_type(Type::Sym(None, s))
}

/// What a fork must leave as it was in its base.
#[derive(Debug, PartialEq)]
struct Seen {
    symbols: SymbolId,
    files: usize,
    generation: u64,
    shape_decls: Vec<SymbolId>,
    info: TypeId,
    signature: Option<String>,
}

fn seen(u: &mut Universe, shape: SymbolId, get: SymbolId) -> Seen {
    Seen {
        symbols: u.next_symbol(),
        files: u.loaded_files(),
        generation: u.generation(),
        shape_decls: u.symbol(shape).decls.clone(),
        info: u.info(get),
        signature: u.method_signature(get),
    }
}

#[test]
fn a_fork_balances_unions_as_its_base() {
    let Some(mut u) = stdlib() else { return };
    let mut types = Vec::new();
    for name in ["Int", "Long", "Short", "Byte", "Char", "Double", "Float"] {
        let c = class(&mut u, "scala", name);
        types.push(sym_type(&mut u, c));
    }
    let three = types[1..3].iter().fold(types[0], |a, &b| u.union(a, b, false));

    let mut fork = u.fork();
    let in_fork = types[3..].iter().fold(three, |a, &b| fork.union(a, b, false));
    drop(fork);
    let in_base = types[3..].iter().fold(three, |a, &b| u.union(a, b, false));
    assert_eq!(in_fork, in_base);
}

#[test]
fn a_fork_leaves_its_base_as_it_was() {
    let Some(mut u) = stdlib() else { return };
    let empty = u.enter_package("<empty>");
    let shape = u.define(symbol("Shape", Kind::Class, empty));
    let get = u.define(symbol("get", Kind::Def, shape));
    let (int, option) = (class(&mut u, "scala", "Int"), class(&mut u, "scala", "Option"));
    let (int_t, option_t) = (sym_type(&mut u, int), sym_type(&mut u, option));
    u.set_info(get, int_t);
    let before = seen(&mut u, shape, get);

    let mut fork = u.fork();
    let lazy_list = class(&mut fork, "scala.collection.immutable", "LazyList");
    assert!(fork.loaded_files() > before.files, "the fork loads a library file");
    let head = fork.member(lazy_list, "head")[0];
    let erased = fork.erased_method(head);
    let head_info = fork.info(head);
    assert_eq!(fork.info(get), int_t);
    fork.set_info(get, option_t);
    let area = fork.define(symbol("area", Kind::Def, shape));
    fork.set_info(area, int_t);
    assert_eq!((fork.member(shape, "area"), fork.info(get)), (vec![area], option_t));
    assert_ne!(fork.method_signature(get), before.signature);

    assert_eq!(seen(&mut u, shape, get), before, "while the fork lives");
    assert!(u.member(shape, "area").is_empty());
    drop(fork);
    assert_eq!(seen(&mut u, shape, get), before, "after the fork");

    assert_eq!(
        class(&mut u, "scala.collection.immutable", "LazyList"),
        lazy_list,
        "the same ids as the fork"
    );
    let head_in_base = u.member(lazy_list, "head")[0];
    assert_eq!((head_in_base, u.erased_method(head)), (head, erased));
    assert_eq!(u.info(head), head_info);
}
