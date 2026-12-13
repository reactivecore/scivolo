// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/sbt/ExtractDependencies.scala

use rustc_hash::FxHashSet;
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// How many types one traversal visits at most.
const MAX_TYPES: usize = 4096;

/// Collects the symbols a type refers to, in the order first met (dotty's
/// `TypeDependencyTraverser`): each named type's symbol but packages', the info of a symbol that
/// is no class and the prefixes; `this` types and constants through their underlying types, the
/// `this` of a class of an object also through the object's, its prefix in dotty; a repeated parameter type `Seq[T] @Repeated` as `<repeated>[T]`. A parameter of a method whose
/// info is traversed is skipped, as dotty's `ParamRef`s are, its info being part of the method's.
/// A symbol is visited once, so that recursive types end.
pub fn referenced_symbols(u: &mut Universe, tpe: TypeId) -> Vec<SymbolId> {
    let mut walk = Walk::default();
    let mut todo = vec![tpe];
    while let Some(t) = todo.pop() {
        if walk.seen.len() >= MAX_TYPES || !walk.seen.insert(t) {
            continue;
        }
        let start = todo.len();
        walk.step(u, t, &mut todo);
        todo[start..].reverse();
    }
    walk.out
}

#[derive(Default)]
struct Walk {
    seen: FxHashSet<TypeId>,
    seen_syms: FxHashSet<SymbolId>,
    /// The methods whose info is traversed.
    methods: FxHashSet<SymbolId>,
    out: Vec<SymbolId>,
}

impl Walk {
    /// Records what type `t` refers to itself and pushes the types to visit next onto `todo`.
    fn step(&mut self, u: &mut Universe, t: TypeId, todo: &mut Vec<TypeId>) {
        let named = match *u.ty(t) {
            Type::TypeRef(p, _) | Type::TermRef(p, _) => u.resolve_ref(t).map(|s| (Some(p), s)),
            Type::Sym(p, s) => Some((p, s)),
            _ => None,
        };
        if let Some((prefix, s)) = named {
            return self.named(u, (t, prefix, s), todo);
        }
        let node = *u.ty(t);
        match node {
            Type::This(c) => {
                todo.extend(u.widen_once(t));
                let owner = u.class_symbol(c).and_then(|c| u.symbol(c).owner);
                if let Some(object) = owner.filter(|&o| u.is_module_class(o)) {
                    todo.push(u.this_type(object));
                }
            }
            Type::Constant(..) | Type::Str(_) => todo.extend(u.widen_once(t)),
            Type::Annotated(..) if let Some(elem) = u.repeated_elem(t) => {
                todo.extend([u.repeated_class(), elem])
            }
            Type::TypeRef(..) | Type::TermRef(..) => {}
            _ => todo.extend(u.parts(t)),
        }
    }

    /// Records symbol `s` of named type `t` of prefix `prefix`, and pushes its info if it is no
    /// class and the prefix.
    fn named(
        &mut self,
        u: &mut Universe,
        (t, prefix, s): (TypeId, Option<TypeId>, SymbolId),
        todo: &mut Vec<TypeId>,
    ) {
        let sym = u.symbol(s);
        let of_method = matches!(sym.kind, Kind::Param | Kind::TypeParam)
            && sym.owner.is_some_and(|o| self.methods.contains(&o));
        if sym.kind == Kind::Package || of_method || !self.seen_syms.insert(s) {
            return;
        }
        self.out.push(s);
        if u.symbol(s).kind.is_term() {
            if u.symbol(s).kind == Kind::Def {
                self.methods.insert(s);
            }
            todo.extend(u.widen_once(t));
        } else if u.symbol(s).kind != Kind::Class {
            todo.push(u.info(s));
        }
        todo.extend(prefix);
    }
}
