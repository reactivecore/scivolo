//! The classes the class files name, by internal name, and the source files of the unit's classes.

use super::Gen;
use syntax::source::Offset;
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

impl Gen<'_, '_> {
    /// Records the classes unit `root` defines by internal name, and where its top-level classes
    /// are defined.
    pub fn collect_classes(&mut self, root: TNodeId) {
        let mut todo = vec![root];
        while let Some(t) = todo.pop() {
            match *self.l.tpd.tree(t) {
                Tree::PackageDef { stats, .. } => todo.extend(self.l.tpd.items(stats)),
                Tree::TypeDef { .. } if let Some(template) = self.l.tpd.class_template(t) => {
                    let c = self.l.tpd.sym(t).expect("a class definition's symbol");
                    self.classes.insert(self.class_name(c), Some(c));
                    if self.original_top(c) == c {
                        self.tops.insert(c, self.l.tpd.span(t).start());
                    }
                    todo.extend(self.l.tpd.items(template.body));
                }
                _ => {}
            }
        }
    }

    /// The file name of the source of class `t`, as `source_index`.
    pub fn source_name(&self, t: TNodeId) -> String {
        let (file, _) = self.l.sources.locate(self.defined_at(t));
        file.name.rsplit('/').next().unwrap_or_default().to_owned()
    }

    /// The index among the unit's files of the source of class `t`: the file of the top-level
    /// class it is in or was lifted out of, also for a class of inlined code (dotty's compilation
    /// unit).
    pub fn source_index(&self, t: TNodeId) -> usize {
        self.l.sources.index(self.defined_at(t))
    }

    /// The offset of the definition of the top-level class that class `t` is in or was lifted
    /// out of, else of `t`.
    fn defined_at(&self, t: TNodeId) -> Offset {
        let top = self.l.tpd.sym(t).map(|c| self.original_top(c));
        top.and_then(|c| self.tops.get(&c).copied()).unwrap_or_else(|| self.l.tpd.span(t).start())
    }

    /// The class of internal name `name`, if the unit defines it or the universe has it.
    pub fn resolve_class(&mut self, name: &str) -> Option<SymbolId> {
        if let Some(&c) = self.classes.get(name) {
            return c;
        }
        let (pkg, rest) = name.rsplit_once('/').unwrap_or(("", name));
        let mut todo = self
            .l
            .u
            .package(&pkg.replace('/', "."))
            .map(|p| (p, rest.to_owned()))
            .into_iter()
            .collect::<Vec<_>>();
        let mut found = None;
        while let Some((owner, rest)) = todo.pop() {
            let cuts = rest.match_indices('$').map(|(i, _)| i).chain([rest.len()]);
            for cut in cuts.collect::<Vec<_>>() {
                let seg = &rest[..cut];
                let decoded = tasty::decode(seg);
                let mut cands = self.l.u.decls_named(owner, &decoded);
                cands.extend(self.l.u.decls_named(owner, &tasty::module_class_name(&decoded)));
                let decls = self.l.u.symbol(owner).decls.iter().copied();
                let target = |t: String| t.strip_suffix('$').unwrap_or(&t) == seg;
                cands.extend(decls.filter(|&d| self.l.u.class_target(d).is_some_and(target)));
                for c in cands.into_iter().filter(|&c| self.l.u.symbol(c).kind == Kind::Class) {
                    let own = self.class_name(c);
                    if own == name {
                        found = Some(c);
                    } else if name.starts_with(&own) && cut < rest.len() {
                        todo.push((c, rest[cut + 1..].to_owned()));
                    }
                }
            }
        }
        self.classes.insert(name.to_owned(), found);
        found
    }
}
