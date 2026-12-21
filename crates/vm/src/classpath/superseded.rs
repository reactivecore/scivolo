//! Classes of directories and jars that a compile has newer versions of.

use super::Classpath;
use std::collections::HashSet;

impl Classpath {
    /// Leaves the definition of the top-level classes and objects `names` (`p.M`), and of the
    /// classes in them, to the provider of missing names: the NIR files of them that the
    /// directories and jars before the library hold are older versions.
    pub fn supersede(&mut self, names: &HashSet<String>) {
        self.superseded.extend(names.iter().cloned());
    }
}

/// Determines whether `names` has the top-level class or object around the class of NIR name
/// `top`, e.g. `p.M` for `p.M$Inner$`.
pub fn is_defined_in(top: &str, names: &HashSet<String>) -> bool {
    let around = top.match_indices('$').map(|(at, _)| &top[..at]);
    around.chain([top]).any(|class| names.contains(class))
}
