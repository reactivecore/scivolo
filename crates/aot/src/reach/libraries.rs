use super::Reach;
use nir::{Attr, DefnKind, GlobalId};

impl Reach<'_> {
    /// Records the C libraries named by `@link` on reached definition `g`, on its owner and on
    /// the owner's ancestors (Scala Native's `Reach.reachAttrs`); none for a definition missing
    /// from the classpath.
    pub fn record_libraries(&mut self, g: GlobalId) {
        let mut pending = vec![g];
        while let Some(g) = pending.pop() {
            if !self.attrs_read.insert(g) {
                continue;
            }
            let Ok(defn) = self.world.defn(g) else { continue };
            let pool = &self.world.pool;
            for attr in &defn.attrs {
                let Attr::Link(name) = attr else { continue };
                let asking = pool.top_name(g).trim_end_matches('$');
                self.libraries.entry(pool.str(*name).to_owned()).or_insert_with(|| asking.to_owned());
            }

            pending.push(self.world.owner(g));
            match &defn.kind {
                DefnKind::Class { parent, traits } | DefnKind::Module { parent, traits } => {
                    pending.extend(parent.iter().chain(traits));
                }
                DefnKind::Trait { traits } => pending.extend(traits),
                _ => {}
            }
        }
    }
}
