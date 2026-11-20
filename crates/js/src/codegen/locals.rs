// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSEncoding.scala
//! Fresh names of locals and labels in a method (dotty's `LocalNameGenerator`).

use std::collections::{HashMap, HashSet};
use tasty::SymbolId;

/// The base name of fresh locals without one.
const FRESH_LOCAL: &str = "x";
/// The base name of the label a `return` leaves.
const RETURN_LABEL: &str = "_return";
/// The local name standing for `$this` (dotty's `nme.SELF`).
const SELF_LOCAL: &str = "this$";
/// The local name standing for `$outer`.
const OUTER_LOCAL: &str = "outer";

/// The names used in one local name scope.
#[derive(Default)]
pub struct LocalNames {
    used: HashSet<String>,
    symbols: HashMap<SymbolId, String>,
    used_labels: HashSet<String>,
    label_symbols: HashMap<SymbolId, String>,
    pub return_label: Option<String>,
}

/// Picks `base`, else `base$2`, `base$3`… the first not in `used`, and marks it used.
fn fresh_in(used: &mut HashSet<String>, base: &str) -> String {
    let mut name = base.to_owned();
    let mut suffix = 1;
    while used.contains(&name) {
        suffix += 1;
        name = format!("{base}${suffix}");
    }
    used.insert(name.clone());
    name
}

impl LocalNames {
    /// Returns a fresh local name from `base`, `x` if none.
    pub fn fresh(&mut self, base: Option<&str>) -> String {
        fresh_in(&mut self.used, base.unwrap_or(FRESH_LOCAL))
    }

    /// Returns the local name of local `s` named `name`, fresh the first time
    /// (`localSymbolName`).
    pub fn of_symbol(&mut self, s: SymbolId, name: &str) -> String {
        if let Some(n) = self.symbols.get(&s) {
            return n.clone();
        }
        let base = match name {
            names::nme::SELF => SELF_LOCAL.to_owned(),
            names::nme::OUTER => OUTER_LOCAL.to_owned(),
            name => tasty::encode(name),
        };
        let n = fresh_in(&mut self.used, &base);
        self.symbols.insert(s, n.clone());
        n
    }

    /// Returns the label name of label `s` named `name`, fresh the first time.
    pub fn of_label(&mut self, s: SymbolId, name: &str) -> String {
        if let Some(n) = self.label_symbols.get(&s) {
            return n.clone();
        }
        let n = fresh_in(&mut self.used_labels, name);
        self.label_symbols.insert(s, n.clone());
        n
    }

    /// Returns the label of the method's `return`s, fresh the first time
    /// (`getEnclosingReturnLabel`).
    pub fn return_label(&mut self) -> String {
        if self.return_label.is_none() {
            self.return_label = Some(fresh_in(&mut self.used_labels, RETURN_LABEL));
        }
        self.return_label.clone().expect("a return label")
    }
}
