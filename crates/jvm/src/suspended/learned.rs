use std::collections::BTreeSet;
use typer::sbt::Dependencies;

/// What the runs learn of the sources besides their classes: what Zinc reads, the SemanticDB
/// occurrences of each file, a later run's after an earlier's, and for a group of the files the
/// Java enums each run seals (`sealed_java_enums`).
#[derive(Default)]
pub struct Learned {
    pub dependencies: Dependencies,
    pub semanticdb: Vec<typer::semanticdb::Occurrences>,
    pub sealed_enums: Vec<BTreeSet<String>>,
}

impl Learned {
    /// Takes what `pickles` hold of the dependencies and SemanticDB occurrences.
    pub fn take(&mut self, pickles: &mut lower::output::Pickles) {
        self.dependencies = std::mem::take(&mut pickles.dependencies);
        self.semanticdb = std::mem::take(&mut pickles.semanticdb);
    }

    /// Adds what a later run learned.
    pub fn include(&mut self, later: Learned) {
        self.dependencies.merge(later.dependencies);
        self.semanticdb.extend(later.semanticdb);
        self.sealed_enums.extend(later.sealed_enums);
    }
}
