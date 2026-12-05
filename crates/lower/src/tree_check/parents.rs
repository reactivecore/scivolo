use super::TreeChecker;
use rustc_hash::FxHashMap;
use typer::tpd::TNodeId;

/// Reports each tree under `root` that is a subtree of two trees, or twice of one.
pub fn check(c: &mut TreeChecker, root: TNodeId) {
    let mut parents: FxHashMap<TNodeId, TNodeId> = FxHashMap::default();
    let mut stack = vec![root];
    while let Some(t) = stack.pop() {
        for child in c.tpd.children(t) {
            match parents.insert(child, t) {
                None => stack.push(child),
                Some(first) => {
                    let what = format!(
                        "{} has two parents: {} and {}",
                        c.described(child),
                        c.described(first),
                        c.described(t)
                    );
                    c.report(child, what);
                }
            }
        }
    }
}
