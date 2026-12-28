mod support;

use std::cell::Cell;
use support::stdlib;
use tasty::{ANY, Changes, Kind, Mark, NOTHING, SymbolId, Type, TypeId, TypeVars, Universe, VarId};

/// A constraint that keeps every bound added, a new bound checked against the others, and
/// counts the marks taken.
#[derive(Default)]
struct Bounds {
    added: Vec<(VarId, TypeId, bool)>,
    marks: Cell<usize>,
}

impl Bounds {
    fn of(&self, v: VarId, upper: bool) -> Vec<TypeId> {
        self.added.iter().filter(|&&(w, _, up)| w == v && up == upper).map(|&(_, t, _)| t).collect()
    }

    fn add(&mut self, u: &mut Universe, v: VarId, t: TypeId, upper: bool) -> bool {
        let others = self.of(v, !upper);
        let consistent = others.into_iter().all(|o| match upper {
            true => u.is_subtype(o, t),
            false => u.is_subtype(t, o),
        });
        consistent && {
            self.added.push((v, t, upper));
            true
        }
    }
}

impl TypeVars for Bounds {
    fn instance(&self, _: VarId) -> Option<TypeId> {
        None
    }
    fn add_lower(&mut self, u: &mut Universe, v: VarId, lo: TypeId) -> bool {
        self.add(u, v, lo, false)
    }
    fn add_upper(&mut self, u: &mut Universe, v: VarId, hi: TypeId) -> bool {
        self.add(u, v, hi, true)
    }
    fn bounds(&self, v: VarId) -> (TypeId, TypeId) {
        (
            self.of(v, false).first().copied().unwrap_or(NOTHING),
            self.of(v, true).first().copied().unwrap_or(ANY),
        )
    }
    fn frozen(&self) -> bool {
        false
    }
    fn mark(&self) -> Mark {
        self.marks.set(self.marks.get() + 1);
        Mark(self.added.len())
    }
    fn rollback(&mut self, m: Mark) {
        self.added.truncate(m.0);
    }
    fn changes_since(&self, m: Mark) -> Changes {
        let added = self.added[m.0..].to_vec();
        let mut vars: Vec<VarId> = added.iter().map(|&(v, _, _)| v).collect();
        vars.dedup();
        Changes { vars, redo: Box::new(added) }
    }
    fn redo(&mut self, changes: Changes) {
        let added = changes.redo.downcast::<Vec<(VarId, TypeId, bool)>>().expect("bounds of this constraint");
        self.added.extend(*added);
    }
}

fn class(u: &mut Universe, full: &str) -> SymbolId {
    let (pkg, name) = full.rsplit_once('.').unwrap();
    let p = u.package(pkg).unwrap();
    u.decl(p, name).unwrap().into_iter().find(|&c| u.symbol(c).kind == Kind::Class).unwrap()
}

fn t(u: &mut Universe, full: &str, args: &[TypeId]) -> TypeId {
    let c = class(u, full);
    let c = u.intern_type(Type::Sym(None, c));
    match args.is_empty() {
        true => c,
        false => u.intern_applied(c, args),
    }
}

#[test]
fn comparisons_constrain_variables() {
    let Some(mut u) = stdlib() else { return };
    let (int, any) = (t(&mut u, "scala.Int", &[]), ANY);
    let x = VarId(0);
    let tx = u.intern_type(Type::Var(x));

    let list_x = t(&mut u, "scala.collection.immutable.List", &[tx]);
    let seq_int = t(&mut u, "scala.collection.Seq", &[int]);
    let mut vars = Bounds::default();
    assert!(u.is_subtype_in(list_x, seq_int, &mut vars));
    assert_eq!(vars.added, [(x, int, true)]);

    let option_int = t(&mut u, "scala.Option", &[int]);
    let option_x = t(&mut u, "scala.Option", &[tx]);
    let mut vars = Bounds::default();
    assert!(u.is_subtype_in(option_int, option_x, &mut vars));
    assert_eq!(vars.added, [(x, int, false)]);

    let f_x = t(&mut u, "scala.Function1", &[tx, int]);
    let f_int = t(&mut u, "scala.Function1", &[int, any]);
    let mut vars = Bounds::default();
    assert!(u.is_subtype_in(f_x, f_int, &mut vars));
    assert_eq!(vars.added, [(x, int, false)]);

    let array_x = t(&mut u, "scala.Array", &[tx]);
    let array_int = t(&mut u, "scala.Array", &[int]);
    let mut vars = Bounds::default();
    assert!(u.is_same_type_in(array_x, array_int, &mut vars));
    assert_eq!(vars.added, [(x, int, false), (x, int, true)]);
}

#[test]
fn contradictions_fail_and_either_rolls_back() {
    let Some(mut u) = stdlib() else { return };
    let (int, boolean) = (t(&mut u, "scala.Int", &[]), t(&mut u, "scala.Boolean", &[]));
    let x = VarId(0);
    let tx = u.intern_type(Type::Var(x));
    let mut vars = Bounds::default();
    assert!(u.is_subtype_in(tx, int, &mut vars));
    assert!(!u.is_subtype_in(boolean, tx, &mut vars));

    let option_x = t(&mut u, "scala.Option", &[tx]);
    let option_bool = t(&mut u, "scala.Option", &[boolean]);
    let option_int = t(&mut u, "scala.Option", &[int]);
    let union = u.intern_type(Type::Or(option_bool, option_int, false));
    let mut vars = Bounds::default();
    vars.added.push((x, int, false));
    assert!(u.is_subtype_in(option_x, union, &mut vars));
    assert_eq!(vars.added, [(x, int, false), (x, int, true)]);

    assert!(!u.is_subtype(tx, int));
    assert!(u.is_subtype(tx, tx));
    assert!(u.is_subtype(NOTHING, tx));
    assert!(u.is_subtype(tx, ANY));
}

#[test]
fn necessary_either_keeps_neither_of_two_unrelated_constraints() {
    let Some(mut u) = stdlib() else { return };
    let (int, boolean) = (t(&mut u, "scala.Int", &[]), t(&mut u, "scala.Boolean", &[]));
    let x = VarId(0);
    let tx = u.intern_type(Type::Var(x));
    let option_x = t(&mut u, "scala.Option", &[tx]);
    let option_bool = t(&mut u, "scala.Option", &[boolean]);
    let option_int = t(&mut u, "scala.Option", &[int]);
    let union = u.intern_type(Type::Or(option_bool, option_int, false));
    let mut vars = Bounds::default();
    assert!(u.is_subtype_in(option_x, union, &mut vars));
    assert_eq!(vars.added, [(x, boolean, true)]);
    let mut vars = Bounds::default();
    assert!(u.is_necessary_subtype_in(option_x, union, &mut vars));
    assert_eq!(vars.added, []);
}

#[test]
fn either_keeps_the_first_constraint_without_comparing_again() {
    let Some(mut u) = stdlib() else { return };
    let int = t(&mut u, "scala.Int", &[]);
    let x = VarId(0);
    let tx = u.intern_type(Type::Var(x));
    let mut union = t(&mut u, "scala.collection.immutable.List", &[tx]);
    let others =
        (2..=22).map(|n| format!("scala.Function{n}")).chain((2..=10).map(|n| format!("scala.Tuple{n}")));
    for name in others {
        let other = t(&mut u, &name, &[]);
        union = u.intern_type(Type::Or(union, other, false));
    }
    let list_int = t(&mut u, "scala.collection.immutable.List", &[int]);
    let mut vars = Bounds::default();
    assert!(u.is_subtype_in(list_int, union, &mut vars));
    assert_eq!(vars.added, [(x, int, false)]);
    assert!(vars.marks.get() < 1000, "{} marks", vars.marks.get());
}

#[test]
fn variables_have_the_atoms_of_their_upper_bound() {
    let Some(mut u) = stdlib() else { return };
    let int = |u: &mut Universe, n| u.intern_type(Type::Constant(tasty::tags::INTconst, n));
    let (one, two) = (int(&mut u, 1), int(&mut u, 2));
    let x = VarId(0);
    let tx = u.intern_type(Type::Var(x));
    let (x_or_1, one_or_2) =
        (u.intern_type(Type::Or(tx, one, false)), u.intern_type(Type::Or(one, two, false)));
    let mut vars = Bounds::default();
    vars.added.push((x, two, true));
    assert!(u.is_subtype_in(x_or_1, one_or_2, &mut vars));
    assert_eq!(vars.added, [(x, two, true)]);
}

#[test]
fn constructor_variables_take_constructors() {
    let Some(mut u) = stdlib() else { return };
    let (int, boolean) = (t(&mut u, "scala.Int", &[]), t(&mut u, "scala.Boolean", &[]));
    let f = VarId(0);
    let tf = u.intern_type(Type::Var(f));
    let f_int = u.intern_applied(tf, &[int]);
    let f_bool = u.intern_applied(tf, &[boolean]);

    let list = t(&mut u, "scala.collection.immutable.List", &[]);
    let list_int = t(&mut u, "scala.collection.immutable.List", &[int]);
    let mut vars = Bounds::default();
    assert!(u.is_subtype_in(list_int, f_int, &mut vars));
    assert_eq!(vars.added, [(f, list, false)]);

    let map_int_bool = t(&mut u, "scala.collection.immutable.Map", &[int, boolean]);
    let mut vars = Bounds::default();
    assert!(u.is_subtype_in(map_int_bool, f_bool, &mut vars));
    let [(_, lambda, false)] = vars.added[..] else { panic!("{:?}", vars.added) };
    assert_eq!(u.show(lambda), "[V: >: scala.Nothing <: scala.Any] =>> Map[Int, <param 0>]");

    let seq = t(&mut u, "scala.collection.Seq", &[]);
    let seq_int = t(&mut u, "scala.collection.Seq", &[int]);
    let mut vars = Bounds::default();
    assert!(u.is_subtype_in(f_int, seq_int, &mut vars));
    assert_eq!(vars.added, [(f, seq, true)]);

    let option_int = t(&mut u, "scala.Option", &[int]);
    assert!(!u.is_subtype_in(option_int, f_bool, &mut Bounds::default()));
}

/// `((P, V, W), Int) <: ((Int, Boolean, Any) | (Any, Any, Boolean), V)` for a type parameter `P` holds by
/// the second alternative; the first, which `P` fits only by assumption, bounds `V` by `Boolean`.
#[test]
fn what_is_a_subtype_may_be_one() {
    let Some(mut u) = stdlib() else { return };
    let (int, boolean) = (t(&mut u, "scala.Int", &[]), t(&mut u, "scala.Boolean", &[]));
    let (v, w) = (VarId(0), VarId(1));
    let (tv, tw) = (u.intern_type(Type::Var(v)), u.intern_type(Type::Var(w)));
    let binder = u.fresh_binder();
    let p = u.intern_type(Type::Param(binder, 0));
    let given = t(&mut u, "scala.Tuple3", &[p, tv, tw]);
    let assumed = t(&mut u, "scala.Tuple3", &[int, boolean, ANY]);
    let certain = t(&mut u, "scala.Tuple3", &[ANY, ANY, boolean]);
    let union = u.intern_type(Type::Or(assumed, certain, false));
    let (a, b) = (t(&mut u, "scala.Tuple2", &[given, int]), t(&mut u, "scala.Tuple2", &[union, tv]));

    let mut vars = Bounds::default();
    assert!(u.is_subtype_in(a, b, &mut vars));
    assert_eq!(vars.added, [(w, boolean, true), (v, int, false)]);

    let mut vars = Bounds::default();
    assert!(u.may_be_subtype_in(a, b, &mut vars));
    assert_eq!(vars.added, [(w, boolean, true), (v, int, false)]);

    let only_assumed = t(&mut u, "scala.Tuple2", &[assumed, tv]);
    let mut vars = Bounds::default();
    assert!(!u.may_be_subtype_in(a, only_assumed, &mut vars));
    assert_eq!(vars.added, []);
}

#[test]
fn class_constructors_compare_as_type_lambdas() {
    let Some(mut u) = stdlib() else { return };
    let (list, seq) =
        (t(&mut u, "scala.collection.immutable.List", &[]), t(&mut u, "scala.collection.Seq", &[]));
    let lambda = |u: &mut Universe, tycon: TypeId| {
        let binder = u.fresh_binder();
        let bounds = u.intern_type(Type::Bounds(NOTHING, ANY));
        let x = u.intern_type(Type::Param(binder, 0));
        let result = u.intern_applied(tycon, &[x]);
        let params = [(u.intern_name("X"), bounds)];
        u.intern_lambda(binder, &params, result)
    };
    let (to_seq, to_list) = (lambda(&mut u, seq), lambda(&mut u, list));
    assert!(u.is_subtype(list, to_seq));
    assert!(!u.is_subtype(seq, to_list));
    assert!(u.is_subtype(to_list, seq));

    let vector = t(&mut u, "scala.collection.immutable.Vector", &[]);
    let joined = u.lub(list, vector);
    assert!(matches!(u.types().get(joined), Type::Lambda { .. }), "{}", u.show(joined));
    assert!(u.is_subtype(list, joined) && u.is_subtype(vector, joined));
    assert_eq!(u.glb(ANY, list), list);
}
