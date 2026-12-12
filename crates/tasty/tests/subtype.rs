//! Subtyping against dotc 3.9.0 (`just subtype-oracle`): the pairs of types in
//! `fixtures/subtype-types.txt`, decided by a bounds check, with the definitions of
//! `fixtures/subtype/Prelude.scala`.

mod support;

use support::{define, named_type, parse, path_prefix, universe};
use tasty::{
    ANY, Binder, FileId, Flags, Kind, NOTHING, NoVars, Registered, SymbolId, Type, TypeId, Universe,
};

#[test]
fn subtyping_matches_dotc() {
    let Some(mut u) = universe() else { return };
    let oracle = include_str!("fixtures/subtype-oracle.tsv");
    let (mut total, mut wrong) = (0, Vec::new());
    for line in oracle.lines() {
        let [a, b, expected] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("bad line {line}") };
        let (ta, tb) = (parse(&mut u, a), parse(&mut u, b));
        let ours = u.is_subtype(ta, tb);
        total += 1;
        if ours.to_string() != expected {
            wrong.push(format!("{a} <: {b}: dotc {expected}, ours {ours}"));
        }
    }
    eprintln!("{} of {total} pairs differ\n{}", wrong.len(), wrong.join("\n"));
    assert!(wrong.is_empty(), "{} of {total} pairs differ", wrong.len());
}

/// A value `y: Int | Null` is no `Int`: its base type as `Int` does not exist, as `Null` is not
/// below `Int`; `s: String | Null` is a `String` (dotc, tests/neg/null-anyval.scala).
#[test]
fn references_to_nullable_unions_of_value_classes_are_no_values_of_the_class() {
    let Some(mut u) = universe() else { return };
    let root = u.root();
    for (union, class, expected) in [
        ("scala.Int | scala.Null", "scala.Int", false),
        ("scala.Null | scala.Long", "scala.Long", false),
        ("java.lang.String | scala.Null", "java.lang.String", true),
        ("scala.Null | java.lang.String", "java.lang.String", true),
    ] {
        let (union_type, class_type) = (parse(&mut u, union), parse(&mut u, class));
        let y = define(&mut u, "y", Kind::Val, root, union_type);
        let y_ref = u.intern_type(Type::Sym(None, y));
        assert_eq!(u.is_subtype(y_ref, class_type), expected, "(y: {union}) <: {class}");
    }
}

#[test]
fn unions_of_singletons_compare_by_atoms() {
    let Some(mut u) = universe() else { return };
    let dotc = [
        ("1", "1 | 2", true),
        ("3", "1 | 2", false),
        ("1 | 2", "1 | 2 | 3", true),
        ("1 | 2 | 3", "1 | 2", false),
        ("1 | 2", "2 | 1", true),
        ("1 | 2", "scala.Int", true),
        ("scala.Int", "1 | 2", false),
        ("scala.Nothing", "1 | 2", true),
        ("scala.Nothing | 1", "1 | 2", true),
        ("1", "scala.Int | java.lang.String", true),
        ("1 | 2", "1 | scala.Int", true),
        ("scala.Int | java.lang.String", "java.lang.String | scala.Int", true),
        ("\"a\" | 1", "\"a\" | 1 | 2", true),
        ("\"b\"", "\"a\" | 1", false),
        ("oracle.a.v.type", "oracle.a.v.type | 1", true),
        ("oracle.a.v.type", "oracle.b.v.type | 1", false),
        ("oracle.a.v.type | 1", "oracle.a.v.type | 1 | 2", true),
        ("oracle.a.type | oracle.b.type", "oracle.b.type | oracle.a.type", true),
        ("scala.Null", "oracle.a.v.type | 1", false),
        ("oracle.a.T", "1 | 2", false),
        ("oracle.O.type", "oracle.O.type | 1", true),
    ];
    for (a, b, expected) in dotc {
        let (ta, tb) = (parse(&mut u, a), parse(&mut u, b));
        assert_eq!(u.is_subtype(ta, tb), expected, "{a} <: {b}");
    }
}

#[test]
fn paths_to_one_value_are_one_atom() {
    let Some(mut u) = universe() else { return };
    let none_ref = parse(&mut u, "scala.None.type");
    let scala = path_prefix(&mut u, "scala");
    let none = u.intern_name("None");
    let none = u.resolve(scala, none, false).unwrap();
    let none_sym = u.intern_type(Type::Sym(None, none));
    let oracle = path_prefix(&mut u, "oracle");
    let o = u.intern_name("O");
    let o = u.resolve(oracle, o, false).unwrap();
    let o_class = u.module_class(o).unwrap();
    let o_class = u.intern_type(Type::Sym(None, o_class));
    let o_this = u.intern_type(Type::This(o_class));
    let pairs =
        [(none_sym, "scala.None.type | 1"), (o_this, "oracle.O.type | 1"), (o_this, "1 | oracle.O.type")];
    for (a, b) in pairs {
        let tb = parse(&mut u, b);
        assert!(u.is_subtype(a, tb), "{} <: {b}", u.show(a));
    }
    let one = parse(&mut u, "1");
    let union = u.intern_type(Type::Or(none_sym, one, false));
    assert!(u.is_subtype(none_ref, union));
    assert!(!u.is_subtype(o_this, union));
}

#[test]
fn module_classes_and_this_of_objects_have_the_object_as_atom() {
    let Some(mut u) = universe() else { return };
    let none_class = named_type(&mut u, "scala.None$");
    let none_or_1 = parse(&mut u, "scala.None.type | 1");
    assert!(u.is_subtype(none_class, none_or_1));
    let (root, template) = (u.root(), u.intern_type(Type::Other(tasty::tags::TEMPLATE)));
    let c = define(&mut u, "C", Kind::Class, root, template);
    let o_class = define(&mut u, "O$", Kind::Class, c, template);
    let o_class_ref = u.intern_type(Type::Sym(None, o_class));
    let o = define(&mut u, "O", Kind::Val, c, o_class_ref);
    let object = Flags::default().with(tasty::tags::OBJECT);
    u.set_flags(o_class, object);
    u.set_flags(o, object);
    let c_ref = u.intern_type(Type::Sym(None, c));
    let c_this = u.intern_type(Type::This(c_ref));
    let o_ref = u.intern_type(Type::Sym(Some(c_this), o));
    let (one, a_or_1) = (parse(&mut u, "1"), parse(&mut u, "oracle.a.type | 1"));
    let o_or_1 = u.intern_type(Type::Or(o_ref, one, false));
    let o_this = u.intern_type(Type::This(o_class_ref));
    assert!(u.is_subtype(o_this, o_or_1));
    assert!(!u.is_subtype(o_this, a_or_1));
}

#[test]
fn stable_methods_are_atoms() {
    let Some(mut u) = universe() else { return };
    let (root, int) = (u.root(), u.class_ref("scala.Int"));
    let d = define(&mut u, "d", Kind::Def, root, int);
    u.set_flags(d, Flags::default().with(tasty::tags::STABLE));
    u.enter(d);
    let (package, one) = (u.intern_type(Type::Package(root)), parse(&mut u, "1"));
    let d_name = u.intern_name("d");
    let d_ref = u.intern_type(Type::TermRef(package, d_name));
    let d_or_1 = u.intern_type(Type::Or(d_ref, one, false));
    let d_sym = u.intern_type(Type::Sym(None, d));
    assert!(u.is_subtype(d_sym, d_or_1));
}

#[test]
fn unions_with_unresolved_parts_compare_by_their_parts() {
    let Some(mut u) = universe() else { return };
    let missing = named_type(&mut u, "oracle.Missing");
    let one = parse(&mut u, "1");
    let missing_or_1 = u.intern_type(Type::Or(missing, one, false));
    assert!(u.is_subtype(missing, missing_or_1));
    let (zero, one_or_2) = (parse(&mut u, "0"), parse(&mut u, "1 | 2"));
    let missing_or_0 = u.intern_type(Type::Or(missing, zero, false));
    assert!(!u.is_subtype(missing_or_0, one_or_2));
}

/// A union of integer constants, its parts parenthesized.
fn shape(u: &Universe, t: TypeId) -> String {
    match *u.types().get(t) {
        Type::Or(x, y, _) => format!("({}|{})", shape(u, x), shape(u, y)),
        Type::Constant(_, n) => n.to_string(),
        _ => panic!("{} is not a union of constants", u.show(t)),
    }
}

#[test]
fn unions_of_constants_grow_balanced_as_in_dotc() {
    let Some(mut u) = universe() else { return };
    let dotc = [
        "1",
        "(1|2)",
        "((1|2)|3)",
        "((1|2)|(3|4))",
        "((1|2)|(3|(4|5)))",
        "((1|(2|3))|(4|(5|6)))",
        "((1|(2|3))|((4|5)|(6|7)))",
        "(((1|2)|(3|4))|((5|6)|(7|8)))",
        "(((1|2)|(3|4))|((5|6)|(7|(8|9))))",
    ];
    let (mut by_lub, mut by_atoms) = (NOTHING, NOTHING);
    for (i, expected) in dotc.into_iter().enumerate() {
        let c = parse(&mut u, &(i + 1).to_string());
        by_lub = u.lub(by_lub, c);
        by_atoms = if i == 0 { c } else { u.atoms_lub(by_atoms, c).unwrap() };
        assert_eq!(shape(&u, by_lub), expected);
        assert_eq!(by_atoms, by_lub, "{expected}");
    }
}

#[test]
fn soft_and_hard_unions_are_distinct_but_equivalent() {
    let Some(mut u) = universe() else { return };
    let (one, two) = (parse(&mut u, "1"), parse(&mut u, "2"));
    let (soft, hard) = (u.lub(one, two), u.lub_as(one, two, false));
    assert_ne!(soft, hard);
    assert!(matches!(u.types().get(soft), Type::Or(_, _, true)));
    assert!(matches!(u.types().get(hard), Type::Or(_, _, false)));
    assert!(u.is_subtype(soft, hard) && u.is_subtype(hard, soft));
}

#[test]
fn balancing_keeps_a_union_of_the_other_softness_whole() {
    let Some(mut u) = universe() else { return };
    let [one, two, three, four] = ["1", "2", "3", "4"].map(|s| parse(&mut u, s));
    let hard = u.lub_as(one, two, false);
    let hard = u.lub_as(hard, three, false);
    let kept = u.union(hard, four, true);
    assert_eq!(*u.types().get(kept), Type::Or(hard, four, true));
    let soft = u.lub(one, two);
    let soft = u.lub(soft, three);
    let balanced = u.union(soft, four, true);
    assert_eq!(shape(&u, balanced), "((1|2)|(3|4))");
}

#[test]
fn bounds_locals_and_this_as_atoms() {
    let Some(mut u) = universe() else { return };
    let (root, int, one) = (u.root(), parse(&mut u, "scala.Int"), parse(&mut u, "1"));
    let sym = |u: &mut Universe, prefix, s| u.intern_type(Type::Sym(prefix, s));
    let or = |u: &mut Universe, a, b| u.intern_type(Type::Or(a, b, false));
    let a = parse(&mut u, "oracle.a.type");
    let below_a = u.intern_type(Type::Bounds(NOTHING, a));
    let t = define(&mut u, "T", Kind::Type, root, below_a);
    let t = sym(&mut u, None, t);
    let (any_bounds, below_one) =
        (u.intern_type(Type::Bounds(NOTHING, ANY)), u.intern_type(Type::Bounds(NOTHING, one)));
    let binder = Binder(FileId(u32::MAX), 0);
    let params = [(u.intern_name("X"), any_bounds)];
    let lambda = u.intern_lambda(binder, &params, below_one);
    let f = define(&mut u, "F", Kind::Type, root, lambda);
    let f = sym(&mut u, None, f);
    let f_int = u.intern_applied(f, &[int]);
    let m = define(&mut u, "m", Kind::Def, root, int);
    let (p, q) = (define(&mut u, "p", Kind::Param, m, int), define(&mut u, "q", Kind::Param, m, int));
    let (p, q) = (sym(&mut u, None, p), sym(&mut u, None, q));
    let a_or_1 = or(&mut u, a, one);
    let (q_or_1, p_or_1) = (or(&mut u, q, one), or(&mut u, p, one));
    let two = parse(&mut u, "2");
    let (f_int_or_2, one_or_2) = (or(&mut u, f_int, two), or(&mut u, one, two));
    let boxed = named_type(&mut u, "oracle.Box");
    let box_this = u.intern_type(Type::This(boxed));
    let v = u.member_of_type(boxed, "v")[0];
    let (this_v, v) = (sym(&mut u, Some(box_this), v), sym(&mut u, None, v));
    let v_or_1 = or(&mut u, v, one);
    assert!(!u.is_subtype(a, t));
    assert!(u.is_subtype(t, a_or_1));
    assert!(u.is_subtype(f_int_or_2, one_or_2));
    assert!(!u.is_subtype(p, q_or_1));
    assert!(u.is_subtype(p, p_or_1));
    assert!(!u.is_subtype(box_this, a_or_1));
    assert!(u.is_subtype(this_v, v_or_1));
}

#[test]
fn union_parts_with_class_symbol_nothing_have_no_atoms() {
    let Some(mut u) = universe() else { return };
    let root = u.root();
    let (one, one_or_2) = (parse(&mut u, "1"), parse(&mut u, "1 | 2"));
    let sym = |u: &mut Universe, s| u.intern_type(Type::Sym(None, s));
    let or_1 = |u: &mut Universe, a| u.intern_type(Type::Or(a, one, false));
    let (below_nothing, unbounded) =
        (u.intern_type(Type::Bounds(NOTHING, NOTHING)), u.intern_type(Type::Bounds(NOTHING, ANY)));
    let (s, x) = (
        define(&mut u, "S", Kind::Type, root, below_nothing),
        define(&mut u, "X", Kind::Type, root, unbounded),
    );
    let (s, x) = (sym(&mut u, s), sym(&mut u, x));
    let below_s = u.intern_type(Type::Bounds(NOTHING, s));
    let t = define(&mut u, "T", Kind::Type, root, below_s);
    let t = sym(&mut u, t);
    let n = define(&mut u, "n", Kind::Val, root, NOTHING);
    let n = sym(&mut u, n);
    let nothing_and_x = u.intern_type(Type::And(NOTHING, x));
    for part in [nothing_and_x, t, n] {
        let union = or_1(&mut u, part);
        assert!(u.is_subtype(union, one_or_2), "{} <: 1 | 2", u.show(union));
    }
    let x_or_1 = or_1(&mut u, x);
    assert!(!u.is_subtype(x_or_1, one_or_2));
}

/// Abstract types `T0 <: 2` and `Tk <: (Tk-1 | 1) & (Tk-1 | 3)`, each with atoms `2`.
fn bound_dag(u: &mut Universe, levels: usize) -> TypeId {
    let root = u.root();
    let (one, two, three) = (parse(u, "1"), parse(u, "2"), parse(u, "3"));
    let mut bound = two;
    let mut t = NOTHING;
    for k in 0..=levels {
        let bounds = u.intern_type(Type::Bounds(NOTHING, bound));
        let s = define(u, &format!("T{k}"), Kind::Type, root, bounds);
        t = u.intern_type(Type::Sym(None, s));
        let (left, right) =
            (u.intern_type(Type::Or(t, one, false)), u.intern_type(Type::Or(t, three, false)));
        bound = u.intern_type(Type::And(left, right));
    }
    t
}

#[test]
fn atoms_of_a_dag_of_bounds_take_one_step_per_node() {
    let Some(mut u) = universe() else { return };
    let two_or_4 = parse(&mut u, "2 | 4");
    let t = bound_dag(&mut u, 40);
    assert!(u.is_subtype(t, two_or_4));
}

#[test]
fn comparisons_of_a_dag_of_bounds_take_one_step_per_pair() {
    let Some(mut u) = universe() else { return };
    let one_or_3 = parse(&mut u, "1 | 3");
    let t = bound_dag(&mut u, 40);
    let start = u.budgets.subtype_steps;
    assert!(!u.is_subtype(t, one_or_3));
    let (one, three, string) = (parse(&mut u, "1"), parse(&mut u, "3"), u.class_ref("java.lang.String"));
    assert!(!u.is_subtype(t, one));
    assert!(!u.is_subtype(t, three));
    assert!(!u.is_subtype(t, string));
    let one_or_t = u.intern_type(Type::Or(one, t, false));
    assert!(!u.is_subtype(one_or_t, three));
    u.lub(t, one);
    u.glb(t, one_or_3);
    let steps = u.budgets.subtype_steps - start;
    assert!(steps < 1_000_000, "took {steps} steps");
}

#[test]
fn outer_this_types_are_seen_from_the_prefix() {
    let Some(mut u) = universe() else { return };
    let outer = named_type(&mut u, "oracle.Outer");
    let outer_class = u.class_symbol(outer).unwrap();
    let decls = u.decl(outer_class, "Inner").unwrap();
    let inner = decls.into_iter().find(|&s| u.symbol(s).kind == Kind::Class).unwrap();
    let this = u.intern_type(Type::This(outer));
    let in_outer = u.intern_type(Type::Sym(Some(this), inner));
    let outer1_inner = parse(&mut u, "oracle.outer1.Inner");
    let seen = u.as_seen_from(in_outer, outer1_inner, inner);
    let outer1 = path_prefix(&mut u, "oracle.outer1");
    assert_eq!(u.types().get(seen), &Type::Sym(Some(outer1), inner));
}

#[test]
fn any_declares_the_universal_members_and_object_adds_eq() {
    let Some(mut u) = universe() else { return };
    let object = parse(&mut u, "java.lang.Object");
    let owners = |u: &mut Universe, name: &str| -> Vec<String> {
        let members = u.member_of_type(object, name);
        members.into_iter().map(|m| u.full_name(u.symbol(m).owner.unwrap())).collect()
    };
    assert_eq!(owners(&mut u, "toString"), ["scala.Any"]);
    assert_eq!(owners(&mut u, "=="), ["scala.Any"]);
    assert_eq!(owners(&mut u, "eq"), ["java.lang.Object"]);
    assert_eq!(owners(&mut u, "synchronized"), ["java.lang.Object"]);
}

#[test]
fn members_of_types() {
    let Some(mut u) = universe() else { return };
    let has = |u: &mut Universe, t: &str, name: &str| {
        let t = parse(u, t);
        !u.member_of_type(t, name).is_empty()
    };
    assert!(has(&mut u, "oracle.a.v.type", "hashCode"));
    assert!(has(&mut u, "\"a\"", "length"));
    assert!(has(&mut u, "1", "+"));
    assert!(has(&mut u, "scala.Option[scala.Int] & scala.Product", "isEmpty"));
    assert!(has(&mut u, "scala.Option[scala.Int] & scala.Product", "productArity"));
    let union = "scala.collection.immutable.List[scala.Int] | scala.collection.immutable.Vector[scala.Int]";
    assert!(has(&mut u, union, "head"));
    assert!(!has(&mut u, union, "::"));
    let nested = format!("{union} | scala.collection.immutable.Nil.type");
    assert!(has(&mut u, &nested, "head"));
    assert!(has(&mut u, "oracle.AB", "f"));
    assert!(has(&mut u, "oracle.AB", "v"));
    assert!(has(&mut u, "oracle.Impl", "f"));
    assert!(!has(&mut u, "oracle.Impl", "g"));
}

#[test]
fn lub_and_glb_are_least_and_greatest_among_the_fixture_types() {
    let Some(mut u) = universe() else { return };
    let names: Vec<&str> =
        include_str!("fixtures/subtype-types.txt").lines().filter(|l| !l.is_empty()).collect();
    let types: Vec<TypeId> = names.iter().map(|n| parse(&mut u, n)).collect();
    let n = types.len();
    let sub: Vec<Vec<bool>> =
        (0..n).map(|i| (0..n).map(|j| u.is_subtype(types[i], types[j])).collect()).collect();
    let mut wrong = Vec::new();
    for i in 0..n {
        for j in 0..n {
            let (a, b) = (types[i], types[j]);
            let (lub, glb) = (u.lub(a, b), u.glb(a, b));
            let pair = format!("{} and {}", names[i], names[j]);
            if !u.is_subtype(a, lub) || !u.is_subtype(b, lub) {
                wrong.push(format!("lub of {pair}, {}, is not above both", u.show(lub)));
            }
            // `Array[Int] & Array[? <: Object]` merges into `Array[? >: Int <: Int & Object]`,
            // as dotty's `glbArgs` does, which is below neither.
            if !has_wildcard_arg(&mut u, glb) && (!u.is_subtype(glb, a) || !u.is_subtype(glb, b)) {
                wrong.push(format!("glb of {pair}, {}, is not below both", u.show(glb)));
            }
            for k in 0..n {
                if sub[i][k] && sub[j][k] && !u.is_subtype(lub, types[k]) {
                    wrong.push(format!("lub of {pair}, {}, is not below {}", u.show(lub), names[k]));
                }
                // A union glb is not checked against `Null`.
                let null = names[k] == "scala.Null" && matches!(u.types().get(glb), Type::Or(..));
                if sub[k][i] && sub[k][j] && !null && !u.is_subtype(types[k], glb) {
                    wrong.push(format!("glb of {pair}, {}, is not above {}", u.show(glb), names[k]));
                }
            }
        }
    }
    let shown: Vec<&String> = wrong.iter().take(40).collect();
    assert!(wrong.is_empty(), "{} failures:\n{shown:#?}", wrong.len());
}

fn has_wildcard_arg(u: &mut Universe, t: TypeId) -> bool {
    let args = u.applied(t).map(|(_, args)| args.to_vec()).unwrap_or_default();
    args.into_iter().any(|a| u.bounds(a).is_some())
}

fn same_type(u: &mut Universe, a: TypeId, b: TypeId) -> bool {
    u.is_subtype(a, b) && u.is_subtype(b, a)
}

#[test]
fn joins_of_unions_as_dotty_s_or_dominator() {
    let Some(mut u) = universe() else { return };
    let dotty = [
        ("scala.Some[scala.Int] | scala.None.type", "scala.Option[scala.Int]"),
        ("oracle.Dog | oracle.Animal", "oracle.Animal"),
        ("oracle.Cov[scala.Int] | oracle.Cov[java.lang.String]", "oracle.Cov[scala.Int | java.lang.String]"),
        (
            "oracle.Contra[scala.Int] | oracle.Contra[java.lang.String]",
            "oracle.Contra[scala.Int & java.lang.String]",
        ),
        ("1 | 2", "scala.Int"),
        ("\"a\" | \"b\"", "java.lang.String"),
        ("scala.Null | java.lang.String", "java.lang.String"),
        ("oracle.a.type | oracle.b.type", "oracle.Box"),
        ("oracle.Box", "oracle.Box"),
    ];
    for (union, expected) in dotty {
        let (t, e) = (parse(&mut u, union), parse(&mut u, expected));
        let joined = u.join(t).unwrap_or_else(|| panic!("{union} has no join"));
        assert!(same_type(&mut u, joined, e), "{union}: {}", u.show(joined));
    }
    let (inv_int, inv_string) =
        (parse(&mut u, "oracle.Inv[scala.Int]"), parse(&mut u, "oracle.Inv[java.lang.String]"));
    let union = u.intern_type(Type::Or(inv_int, inv_string, false));
    let joined = u.join(union).unwrap();
    let Some((_, &[arg])) = u.applied(joined) else { panic!("{}", u.show(joined)) };
    let Type::Bounds(lo, hi) = *u.types().get(arg) else { panic!("{}", u.show(joined)) };
    let (glb, lub) =
        (parse(&mut u, "scala.Int & java.lang.String"), parse(&mut u, "scala.Int | java.lang.String"));
    assert!(same_type(&mut u, lo, glb) && same_type(&mut u, hi, lub), "{}", u.show(joined));
}

#[test]
fn joins_widen_class_type_parameters_through_their_prefix_arguments() {
    let Some(mut u) = universe() else { return };
    let (option_int, int, one) =
        (parse(&mut u, "scala.Option[scala.Int]"), parse(&mut u, "scala.Int"), parse(&mut u, "1"));
    let option = u.class_symbol(option_int).unwrap();
    let a = u.type_params(option)[0];
    let x = u.fresh_skolem(option_int);
    let x_a = u.intern_type(Type::Sym(Some(x), a));
    let union = u.intern_type(Type::Or(x_a, one, false));
    let joined = u.join(union).unwrap();
    assert!(same_type(&mut u, joined, int), "{}", u.show(joined));
}

/// Defines `type name[X] = X match { case scala.Int => body }` in the root package.
fn match_alias(u: &mut Universe, name: &str, body: &str) -> TypeId {
    let binder = u.fresh_binder();
    let (int, body) = (parse(u, "scala.Int"), parse(u, body));
    let case = u.intern_type(Type::MatchCase(int, body));
    let x = u.intern_type(Type::Param(binder, 0));
    let matched = u.intern_match(ANY, x, &[case]);
    let unbounded = u.intern_type(Type::Bounds(NOTHING, ANY));
    let params = [(u.intern_name("X"), unbounded)];
    let lambda = u.intern_lambda(binder, &params, matched);
    let alias = u.intern_type(Type::Alias(lambda));
    let root = u.root();
    let s = define(u, name, Kind::Type, root, alias);
    u.intern_type(Type::Sym(None, s))
}

/// `M[T] | N[T]` for `M` and `N` aliases of one match type joins to it, not to its bound `Any`.
#[test]
fn joins_widen_match_type_aliases_one_step_to_their_match_type() {
    let Some(mut u) = universe() else { return };
    let (root, unbounded) = (u.root(), u.intern_type(Type::Bounds(NOTHING, ANY)));
    let t = define(&mut u, "T", Kind::TypeParam, root, unbounded);
    let t = u.intern_type(Type::Sym(None, t));
    let (m, n) = (match_alias(&mut u, "M", "oracle.Dog"), match_alias(&mut u, "N", "oracle.Dog"));
    let (m_t, n_t) = (u.intern_applied(m, &[t]), u.intern_applied(n, &[t]));
    let union = u.intern_type(Type::Or(m_t, n_t, false));
    let joined = u.join(union).unwrap();
    assert!(same_type(&mut u, joined, m_t), "{}", u.show(joined));
}

/// `M[T] <: N[T]` for match types on `T` whose cases' bodies conform (`MatchCase[Pat, +Body]`).
#[test]
fn match_types_compare_their_cases_covariantly_in_the_body() {
    let Some(mut u) = universe() else { return };
    let (root, unbounded) = (u.root(), u.intern_type(Type::Bounds(NOTHING, ANY)));
    let t = define(&mut u, "T", Kind::TypeParam, root, unbounded);
    let t = u.intern_type(Type::Sym(None, t));
    let (m, n) = (match_alias(&mut u, "M", "oracle.Dog"), match_alias(&mut u, "N", "oracle.Animal"));
    let (m_t, n_t) = (u.intern_applied(m, &[t]), u.intern_applied(n, &[t]));
    assert!(u.is_subtype(m_t, n_t));
    assert!(!u.is_subtype(n_t, m_t));
}

#[test]
fn glbs_merge_arguments_by_variance() {
    let Some(mut u) = universe() else { return };
    let dotty = [
        ("oracle.Dog", "oracle.Animal", "oracle.Dog"),
        ("1", "2", "scala.Nothing"),
        ("1 | 2", "scala.Int", "1 | 2"),
        ("oracle.Cov[scala.Int]", "oracle.Cov[java.lang.String]", "oracle.Cov[scala.Int & java.lang.String]"),
        (
            "oracle.Contra[scala.Int]",
            "oracle.Contra[java.lang.String]",
            "oracle.Contra[scala.Int | java.lang.String]",
        ),
        ("oracle.Inv[? <: oracle.Animal]", "oracle.Inv[? <: oracle.Dog]", "oracle.Inv[? <: oracle.Dog]"),
    ];
    for (a, b, expected) in dotty {
        let [ta, tb, te] = [a, b, expected].map(|t| parse(&mut u, t));
        let glb = u.glb(ta, tb);
        assert!(same_type(&mut u, glb, te), "{a} & {b}: {}", u.show(glb));
    }
    let (inv_int, inv_string) =
        (parse(&mut u, "oracle.Inv[scala.Int]"), parse(&mut u, "oracle.Inv[java.lang.String]"));
    let glb = u.glb(inv_int, inv_string);
    assert_eq!(*u.types().get(glb), Type::And(inv_int, inv_string));
}

#[test]
fn least_classes_as_dotty_s_class_symbol() {
    let Some(mut u) = universe() else { return };
    let root = u.root();
    let dog = parse(&mut u, "oracle.Dog");
    let unbounded = u.intern_type(Type::Bounds(NOTHING, ANY));
    let below_dog = u.intern_type(Type::Bounds(NOTHING, dog));
    let t = define(&mut u, "T", Kind::TypeParam, root, unbounded);
    let d = define(&mut u, "D", Kind::Type, root, below_dog);
    let locals = [("T", t), ("D", d)].map(|(n, s)| (n, u.intern_type(Type::Sym(None, s))));
    // (type, its `classSymbol` in dotty, `None` for `NoSymbol`)
    let rows = [
        ("oracle.Dog & oracle.Animal", Some("oracle.Dog")),
        ("oracle.Animal & oracle.Dog", Some("oracle.Dog")),
        ("oracle.Dog & java.lang.String", None),
        ("oracle.AB", None),
        ("scala.Nothing | oracle.Dog", Some("oracle.Dog")),
        ("oracle.Dog | oracle.Animal", Some("oracle.Animal")),
        ("oracle.Cov[scala.Int] | oracle.Cov[java.lang.String]", Some("oracle.Cov")),
        ("oracle.Pair[scala.Int]", Some("scala.Tuple2")),
        ("oracle.BoxInt", Some("oracle.Box")),
        ("D", Some("oracle.Dog")),
        ("D & oracle.Animal", Some("oracle.Dog")),
        ("T", Some("scala.Any")),
        ("T & java.lang.String", Some("java.lang.String")),
        ("D | T", Some("scala.Any")),
    ];
    for (t, expected) in rows {
        let ty = support::parse_with(&mut u, t, &locals);
        let expected = expected.map(|c| {
            let c = parse(&mut u, c);
            u.sym_ref(c).unwrap().1
        });
        let actual = u.least_class(ty);
        let show = actual.map(|c| u.symbol(c).name.clone());
        assert_eq!(actual, expected, "{t}: {show:?}");
    }
}

#[test]
fn gadt_bounds_take_part_in_subtyping() {
    let Some(mut u) = universe() else { return };
    let root = u.root();
    let unbounded = u.intern_type(Type::Bounds(NOTHING, ANY));
    let t = define(&mut u, "T", Kind::TypeParam, root, unbounded);
    let t_ref = u.intern_type(Type::Sym(None, t));
    let [int, string, null] = ["scala.Int", "java.lang.String", "scala.Null"].map(|s| parse(&mut u, s));
    let or_null = |u: &mut Universe, x| u.intern_type(Type::Or(x, null, false));
    let (t_or_null, int_or_null) = (or_null(&mut u, t_ref), or_null(&mut u, int));
    let checks = |u: &mut Universe| {
        [
            u.is_subtype(t_ref, int),
            u.is_subtype(int, t_ref),
            u.is_subtype(t_or_null, int_or_null),
            u.is_subtype(int, t_or_null),
            u.is_subtype(string, t_ref),
        ]
    };
    assert_eq!(checks(&mut u), [false; 5]);
    assert_eq!(u.set_gadt_bounds(t, Some((int, int))), None);
    assert_eq!(checks(&mut u), [true, true, true, true, false]);
    assert_eq!(u.set_gadt_bounds(t, Some((NOTHING, int))), Some((int, int)));
    assert_eq!(checks(&mut u), [true, false, true, false, false]);
    u.set_gadt_bounds(t, None);
    assert!(!u.has_gadt_bounds());
    assert_eq!(checks(&mut u), [false; 5]);
}

/// Defines unbounded type parameters `names`, registers each in the GADT constraint at the
/// level given with it, and returns references to them.
fn gadt_symbols<const N: usize>(u: &mut Universe, names: [(&str, u32); N]) -> [(SymbolId, TypeId); N] {
    let root = u.root();
    let unbounded = u.intern_type(Type::Bounds(NOTHING, ANY));
    names.map(|(name, level)| {
        let s = define(u, name, Kind::TypeParam, root, unbounded);
        u.gadt_add(&[Registered { sym: s, lo: NOTHING, hi: ANY }], level);
        (s, u.intern_type(Type::Sym(None, s)))
    })
}

#[test]
fn gadt_comparisons_narrow_registered_symbols() {
    let Some(mut u) = universe() else { return };
    let [(t, t_ref)] = gadt_symbols(&mut u, [("T", 0)]);
    let [int, string] = ["scala.Int", "java.lang.String"].map(|s| parse(&mut u, s));

    assert!(!u.is_subtype(t_ref, int), "a comparison outside GADT mode narrows nothing");
    assert_eq!(u.gadt().bounds(t), Some((NOTHING, ANY)));
    assert_eq!(u.gadt_bounds(t), None, "registered, not narrowed");
    assert!(!u.gadt().is_narrowing());

    assert!(u.constrain_gadt_in(t_ref, int, &mut NoVars));
    assert_eq!(u.gadt_bounds(t), Some((NOTHING, int)));
    assert!(u.gadt().is_narrowing());

    let mark = u.gadt().mark();
    assert!(!u.constrain_gadt_in(string, t_ref, &mut NoVars), "String is no Int");
    assert_eq!(u.gadt().mark(), mark, "a failed bound leaves the constraint as it was");

    assert!(u.constrain_gadt_in(int, t_ref, &mut NoVars));
    assert_eq!(u.gadt().entry(t).and_then(|e| e.instance), Some(int), "equal bounds replace");
    assert!(u.is_subtype(t_ref, int) && u.is_subtype(int, t_ref));
}

#[test]
fn base_types_found_while_a_gadt_bound_is_narrowed_are_not_remembered() {
    let Some(mut u) = universe() else { return };
    let [(_, t_ref)] = gadt_symbols(&mut u, [("T", 0)]);
    let (inv_int, int) = (parse(&mut u, "oracle.Inv[scala.Int]"), parse(&mut u, "scala.Int"));
    let (inv_tycon, _) = u.applied(inv_int).unwrap();
    let inv = u.class_symbol(inv_int).unwrap();
    let inv_t = u.intern_applied(inv_tycon, &[t_ref]);
    let both = u.intern_type(Type::And(inv_t, inv_int));

    let mark = u.gadt().mark();
    assert!(u.constrain_gadt_in(int, t_ref, &mut NoVars) && u.constrain_gadt_in(t_ref, int, &mut NoVars));
    assert!(u.gadt().is_narrowing());
    let narrowed = u.base_type(both, inv).unwrap();
    assert!(u.is_subtype(narrowed, inv_t) && u.is_subtype(narrowed, inv_int));

    u.gadt_mut().rollback(mark);
    assert!(!u.gadt().is_narrowing() && !u.is_subtype(inv_t, inv_int));
    let plain = u.base_type(both, inv).unwrap();
    assert!(u.is_subtype(plain, inv_t) && u.is_subtype(plain, inv_int), "{}", u.show(plain));
}

#[test]
fn base_types_found_under_bounds_a_case_sets_are_not_remembered() {
    let Some(mut u) = universe() else { return };
    let [(t, t_ref)] = gadt_symbols(&mut u, [("T", 0)]);
    let (inv_int, int) = (parse(&mut u, "oracle.Inv[scala.Int]"), parse(&mut u, "scala.Int"));
    let (inv_tycon, _) = u.applied(inv_int).unwrap();
    let inv = u.class_symbol(inv_int).unwrap();
    let inv_t = u.intern_applied(inv_tycon, &[t_ref]);
    let both = u.intern_type(Type::And(inv_t, inv_int));

    let mark = u.gadt().mark();
    u.set_gadt_bounds(t, Some((int, int)));
    assert!(u.gadt().is_narrowing());
    let narrowed = u.base_type(both, inv).unwrap();
    assert!(u.is_subtype(narrowed, inv_t) && u.is_subtype(narrowed, inv_int));

    u.gadt_mut().rollback(mark);
    assert!(!u.gadt().is_narrowing() && !u.is_subtype(inv_t, inv_int));
    let plain = u.base_type(both, inv).unwrap();
    assert!(u.is_subtype(plain, inv_t) && u.is_subtype(plain, inv_int), "{}", u.show(plain));
}

#[test]
fn gadt_symbols_ordered_both_ways_unify_keeping_the_shallower() {
    let Some(mut u) = universe() else { return };
    for (deeper_first, kept) in [(false, 0), (true, 1)] {
        let levels = if deeper_first { [1, 0] } else { [0, 1] };
        let [(a, a_ref), (b, b_ref)] = gadt_symbols(&mut u, [("A", levels[0]), ("B", levels[1])]);
        assert!(u.constrain_gadt_in(a_ref, b_ref, &mut NoVars));
        assert!(u.gadt().is_less(a, b));
        assert!(u.constrain_gadt_in(b_ref, a_ref, &mut NoVars));
        let ((kept, kept_ref), removed) = if kept == 0 { ((a, a_ref), b) } else { ((b, b_ref), a) };
        assert_eq!(u.gadt().entry(removed).and_then(|e| e.instance), Some(kept_ref));
        assert!(u.gadt().entry(kept).is_some_and(|e| e.instance.is_none() && e.lower.is_empty()));
        u.gadt_mut().rollback(tasty::Mark(0));
    }
}

#[test]
fn gadt_applications_of_type_constructors_narrow_only_through_injective_ones() {
    let Some(mut u) = universe() else { return };
    let binder = u.fresh_binder();
    let x = u.intern_name("X");
    let any_lambda = u.intern_lambda(binder, &[(x, ANY)], ANY);
    let hk = u.intern_type(Type::Bounds(NOTHING, any_lambda));
    let root = u.root();
    let [f, g] = ["F", "G"].map(|n| define(&mut u, n, Kind::TypeParam, root, hk));
    u.gadt_add(
        &[
            Registered { sym: f, lo: NOTHING, hi: any_lambda },
            Registered { sym: g, lo: NOTHING, hi: any_lambda },
        ],
        0,
    );
    let [(a, a_ref)] = gadt_symbols(&mut u, [("A", 0)]);
    let [f_ref, g_ref] = [f, g].map(|s| u.intern_type(Type::Sym(None, s)));
    let [int, list] = ["scala.Int", "scala.collection.immutable.List"].map(|s| parse(&mut u, s));
    let (f_a, g_int) = (u.intern_applied(f_ref, &[a_ref]), u.intern_applied(g_ref, &[int]));

    assert!(u.constrain_gadt_in(f_ref, g_ref, &mut NoVars));
    assert!(u.gadt().is_less(f, g));
    assert!(!u.constrain_gadt_in(f_a, g_int, &mut NoVars), "F < G: arguments compared frozen");
    assert_eq!(u.gadt_bounds(a), None);
    u.gadt_mut().rollback(tasty::Mark(0));

    let option = parse(&mut u, "scala.Option");
    u.gadt_add(&[Registered { sym: f, lo: option, hi: option }], 0);
    u.gadt_add(&[Registered { sym: g, lo: option, hi: any_lambda }], 0);
    let [(a, a_ref)] = gadt_symbols(&mut u, [("A", 0)]);
    let f_a = u.intern_applied(f_ref, &[a_ref]);
    assert!(!u.constrain_gadt_in(f_a, g_int, &mut NoVars), "F = Option, G >: Option: G may be [t] =>> Any");
    assert_eq!(u.gadt_bounds(a), None);

    let (list_a, list_int) = (u.intern_applied(list, &[a_ref]), u.intern_applied(list, &[int]));
    assert!(u.constrain_gadt_in(list_a, list_int, &mut NoVars), "a class is injective");
    assert_eq!(u.gadt_bounds(a), Some((NOTHING, int)));
}

#[test]
fn gadt_narrowing_in_either_branch_keeps_the_weaker_or_none() {
    let Some(mut u) = universe() else { return };
    let [(t, t_ref)] = gadt_symbols(&mut u, [("T", 0)]);
    let [int, string, matchable] =
        ["scala.Int", "java.lang.String", "scala.Matchable"].map(|s| parse(&mut u, s));
    let int_or_string = u.intern_type(Type::Or(int, string, false));
    let int_or_matchable = u.intern_type(Type::Or(int, matchable, false));

    assert!(u.constrain_gadt_in(t_ref, int_or_string, &mut NoVars));
    assert_eq!(u.gadt().bounds(t), Some((NOTHING, ANY)), "neither branch's bound is necessary");

    assert!(u.constrain_gadt_in(t_ref, int_or_matchable, &mut NoVars));
    assert_eq!(u.gadt_bounds(t), Some((NOTHING, matchable)), "the weaker bound is kept");
}

#[test]
fn opaque_aliases_through_this_are_remembered_per_comparison_owner() {
    let mut u = Universe::empty();
    let root = u.root();
    let class = |u: &mut Universe, name: &str, flags| {
        let decls = Vec::new();
        let s = tasty::Symbol {
            name: name.into(),
            kind: Kind::Class,
            owner: Some(root),
            flags,
            target: None,
            is_extern: false,
            name_kind: tasty::NameKind::Simple,
            decls,
            tree: None,
        };
        u.define(s)
    };
    let (x, c) = (
        class(&mut u, "X", Flags::default()),
        class(&mut u, "C", Flags::default().with(tasty::tags::OPAQUE)),
    );
    let unbounded = u.intern_type(Type::Bounds(NOTHING, ANY));
    let opaque = define(&mut u, "U", Kind::Type, c, unbounded);
    u.set_flags(opaque, Flags::default().with(tasty::tags::OPAQUE));
    let x_ref = u.intern_type(Type::Sym(None, x));
    u.set_opaque_alias(opaque, x_ref);
    let inside = define(&mut u, "inside", Kind::Def, c, x_ref);
    let outside = define(&mut u, "outside", Kind::Def, root, x_ref);
    let c_ref = u.intern_type(Type::Sym(None, c));
    let this = u.intern_type(Type::This(c_ref));
    let u_ref = u.intern_type(Type::Sym(Some(this), opaque));

    let seen = |u: &mut Universe, owner| {
        u.set_comparison_owner(Some(owner));
        [u.is_subtype(u_ref, x_ref), u.is_subtype(x_ref, u_ref), u.base_type(u_ref, x).is_some()]
    };
    for _ in 0..2 {
        assert_eq!(seen(&mut u, inside), [true; 3]);
        assert_eq!(seen(&mut u, inside), [true; 3]);
        assert_eq!(seen(&mut u, outside), [false; 3]);
        assert_eq!(seen(&mut u, outside), [false; 3]);
    }
}
