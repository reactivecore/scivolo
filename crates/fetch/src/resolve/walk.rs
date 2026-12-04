// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/core/shared/src/main/scala/coursier/core/Resolution.scala (orderedDependencies)
//   modules/core/shared/src/main/scala/coursier/core/DependencySet.scala (covers)

use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use super::children::{Overrides, children};
use super::{Edge, Resolver, excludes};
use crate::pom::Module;
use crate::version::Version;

/// One walk of the graph with the versions selected so far: the dependencies reached, in order,
/// and the highest version asked for each module.
pub struct Walk {
    pub reached: Vec<Edge>,
    pub selected: HashMap<Module, Version>,
}

/// What tells two edges to the same module, type and classifier apart besides their exclusions.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Identity {
    /// Also the dependency management they carry, as Coursier's version selection.
    WithOverrides,
    /// Nothing else, as Coursier's `orderedDependencies`.
    WithoutOverrides,
}

/// The walk's identity of an edge apart from its exclusions and overrides: module, type,
/// classifier and whether it is followed.
type WalkKey = (Module, String, String, bool);

/// The exclusions and overrides of the edges walked with one [`WalkKey`].
type Walked = HashMap<WalkKey, Vec<(Rc<[Module]>, Rc<Overrides>)>>;

impl Resolver<'_> {
    /// Walks the graph from `roots`, the first of each module, breadth first with the versions in
    /// `selected`, not below a module without one, and collects the versions asked for, the
    /// roots' too, as Coursier's resolution rounds. An edge is walked again only when it excludes
    /// less than one walked before or, by `identity`, carries other overrides.
    pub fn walk(
        &mut self,
        roots: &[Edge],
        selected: &HashMap<Module, Version>,
        identity: Identity,
    ) -> Result<Walk, String> {
        let mut asked: HashMap<Module, Version> = HashMap::new();
        let mut queue: VecDeque<Edge> = VecDeque::new();
        for root in roots {
            ask(&mut asked, root)?;
            if !queue.iter().any(|q| q.module == root.module) {
                queue.push_back(root.clone());
            }
        }

        let mut done = Walked::new();
        let mut reached = Vec::new();
        while let Some(edge) = queue.pop_front() {
            let Some(version) = selected.get(&edge.module) else { continue };
            if covered(&done, &edge, identity) {
                continue;
            }
            let walked = (Rc::clone(&edge.exclusions), Rc::clone(&edge.overrides));
            done.entry(walk_key(&edge)).or_default().push(walked);
            reached.push(edge.clone());
            if !edge.transitive {
                continue;
            }
            if !self.index.contains_key(&(edge.module.clone(), version.to_string())) {
                self.prefetch_poms(std::iter::once(&edge).chain(&queue), selected);
            }
            let project = self.project(&edge.module, version.as_str())?;
            for child in children(&edge, &self.projects[project]) {
                ask(&mut asked, &child)?;
                if !covered(&done, &child, identity) {
                    queue.push_back(child);
                }
            }
        }
        Ok(Walk { reached, selected: asked })
    }

    /// Fetches the POMs of `edges` at their `selected` versions that are not loaded yet, with
    /// their parents and imported BOMs, many at once.
    fn prefetch_poms<'e>(
        &mut self,
        edges: impl Iterator<Item = &'e Edge>,
        selected: &HashMap<Module, Version>,
    ) {
        let coordinates = edges
            .filter_map(|e| {
                let version = selected.get(&e.module)?.as_str();
                let loaded = self.index.contains_key(&(e.module.clone(), version.to_owned()));
                (!loaded).then(|| (e.module.clone(), version.to_owned()))
            })
            .collect();
        self.prefetch_tree(coordinates);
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

/// Determines whether an edge walked before is `edge` with exclusions that `edge`'s exclusions
/// cover and, by `identity`, the same overrides.
fn covered(done: &Walked, edge: &Edge, identity: Identity) -> bool {
    let same_overrides = |o: &Rc<Overrides>| {
        identity == Identity::WithoutOverrides || Rc::ptr_eq(o, &edge.overrides) || **o == *edge.overrides
    };
    done.get(&walk_key(edge)).is_some_and(|walked| {
        walked.iter().any(|(e, o)| e.iter().all(|m| excludes(&edge.exclusions, m)) && same_overrides(o))
    })
}
