// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Dependencies.scala
//! The values free in lifted functions and the calls that pass them on (dotty's `markFree`,
//! `markCalled` and the fixpoint of `computeFreeVars`).

use super::lambda_lift::Function;
use super::local_lift::Captured;
use super::narrowed::narrow_logic_owner;
use crate::Lower;
use tasty::{Kind, SymbolId};

/// What a function calls: another function, or a local class's constructor it passes a value.
#[derive(PartialEq)]
pub enum Callee {
    Function(usize),
    Value(SymbolId),
}

/// The functions each function calls, by index.
pub type Calls = Vec<(usize, Vec<Callee>)>;

/// The constructor parameters of lifted local class `class` standing for `values`, if `f` is in
/// its constructor and it has one for each (dotty's `nestedInConstructor` of `markFree`).
pub fn ctor_params(l: &Lower, f: &Function, class: SymbolId, values: &[SymbolId]) -> Option<Vec<SymbolId>> {
    f.ctor.then_some(())?;
    values
        .iter()
        .map(|&v| l.lifted.captured_params.get(&Captured { holder: class, value: v }).copied())
        .collect()
}

/// Records that function `caller` calls `callee`.
pub fn add_call(called: &mut Calls, caller: usize, callee: Callee) {
    match called.iter_mut().find(|(c, _)| *c == caller) {
        Some((_, callees)) if !callees.contains(&callee) => callees.push(callee),
        Some(_) => {}
        None => called.push((caller, vec![callee])),
    }
}

/// Passes on to each caller of `called` the values its callees capture, whether they need `this`
/// and the class they go into, until nothing changes.
pub fn close_over_calls(l: &Lower, functions: &mut [Function], called: &Calls) {
    loop {
        let mut changed = false;
        for (caller, callees) in called {
            for callee in callees {
                let captured = match *callee {
                    Callee::Function(j) => {
                        changed |= functions[j].this && !functions[*caller].this;
                        functions[*caller].this |= functions[j].this;
                        if let Some(c) = functions[j].into {
                            changed |= narrow_logic_owner(l, &mut functions[*caller], c);
                        }
                        functions[j].captured.clone()
                    }
                    Callee::Value(s) => vec![s],
                };
                for s in captured {
                    changed |= mark_free(l, functions, s, *caller);
                }
            }
        }
        if !changed {
            break;
        }
    }
}

/// Marks local value `s` free in function `i` and the functions it is in, up to the one defining
/// `s` or the value `s` is in, outermost first; whether that added any.
pub fn mark_free(l: &Lower, functions: &mut [Function], s: SymbolId, i: usize) -> bool {
    let mut owner = l.u.symbol(s).owner;
    while let Some(o) =
        owner.filter(|&o| l.u.symbol(o).kind == Kind::Val && functions.iter().all(|f| f.sym != o))
    {
        owner = l.u.symbol(o).owner;
    }
    let mut chain = Vec::new();
    let mut k = Some(i);
    while let Some(j) = k.filter(|&j| Some(functions[j].sym) != owner) {
        chain.push(j);
        k = functions[j].parent;
    }
    if k.is_none() && functions.iter().any(|f| Some(f.sym) == owner) {
        return false;
    }
    let mut added = false;
    for &j in chain.iter().rev() {
        if functions[j].captured.contains(&s) {
            continue;
        }
        functions[j].captured.push(s);
        added = true;
    }
    added
}
