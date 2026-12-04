// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/core/shared/src/main/scala/coursier/core/Resolution.scala (orderedDependencies)
//   modules/core/shared/src/main/scala/coursier/core/DependencySet.scala (covers)

use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use super::children::children;
use super::{Edge, Resolver};
use crate::pom::Module;
use crate::version::Version;

/// One walk of the graph with the versions selected so far: the dependencies reached, in order,
/// and the highest version asked for each module.
pub struct Walk {
    pub reached: Vec<Edge>,
    pub selected: HashMap<Module, Version>,
}

/// The walk's identity of an edge apart from its exclusions: module, type, classifier and whether
/// it is followed.
type WalkKey = (Module, String, String, bool);

impl Resolver<'_> {
    /// Walks the graph from `roots`, the first of each module, breadth first with the versions in
    /// `selected`, not below a module without one, and collects the versions asked for, the
    /// roots' too. An edge is walked again only when it excludes less than one walked before.
    pub fn walk(&mut self, roots: &[Edge], selected: &HashMap<Module, Version>) -> Result<Walk, String> {
        let mut asked: HashMap<Module, Version> = HashMap::new();
        let mut queue: VecDeque<Edge> = VecDeque::new();
        for root in roots {
            ask(&mut asked, root)?;
            if !queue.iter().any(|q| q.module == root.module) {
                queue.push_back(root.clone());
            }
        }

        let mut done: HashMap<WalkKey, Vec<Rc<[Module]>>> = HashMap::new();
        let mut reached = Vec::new();
        while let Some(edge) = queue.pop_front() {
            let Some(version) = selected.get(&edge.module) else { continue };
            if covered(&done, &edge) {
                continue;
            }
            done.entry(walk_key(&edge)).or_default().push(Rc::clone(&edge.exclusions));
            reached.push(edge.clone());
            if !edge.transitive {
                continue;
            }
            let project = self.project(&edge.module, version.as_str())?;
            for child in children(&edge, &self.projects[project]) {
                ask(&mut asked, &child)?;
                if !covered(&done, &child) {
                    queue.push_back(child);
                }
            }
        }
        Ok(Walk { reached, selected: asked })
    }
}

/// Records that `edge` asks for its version of its module, keeping the highest.
fn ask(asked: &mut HashMap<Module, Version>, edge: &Edge) -> Result<(), String> {
    let module = &edge.module;
    let version =
        Version::parse(&edge.version).map_err(|e| format!("{}:{}: {e}", module.group, module.artifact))?;
    if asked.get(module).is_none_or(|v| *v < version) {
        asked.insert(module.clone(), version);
    }
    Ok(())
}

/// Returns the walk's identity of `edge`.
fn walk_key(edge: &Edge) -> WalkKey {
    (edge.module.clone(), edge.kind.clone(), edge.classifier.clone(), edge.transitive)
}

/// Whether an edge walked before is `edge` with a subset of its exclusions.
fn covered(done: &HashMap<WalkKey, Vec<Rc<[Module]>>>, edge: &Edge) -> bool {
    done.get(&walk_key(edge))
        .is_some_and(|walked| walked.iter().any(|w| w.iter().all(|m| edge.exclusions.contains(m))))
}
