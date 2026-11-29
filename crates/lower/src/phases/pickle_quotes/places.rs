use crate::Lower;
use crate::symbols::has;
use tasty::tags::MACRO;
use typer::tpd::{TNodeId, Tree};

/// Where the quotes lowered lie.
#[derive(Clone)]
pub struct Place {
    /// The index of the source file of the unit's definition they are in, if known.
    pub file: Option<usize>,
    /// The source path of the library inline method whose expansion they are in, if any.
    pub library: Option<String>,
}

impl Place {
    /// The place of the parts of `t`, its bindings and expansion, if it is the expansion of a
    /// library inline method; not for a macro's, whose trees lie in the source of the call.
    pub fn of_expansion(&self, l: &Lower, t: TNodeId) -> Option<(Place, Vec<TNodeId>)> {
        let Tree::Inlined { call: Some(mut call), bindings, expansion } = *l.tpd.tree(t) else { return None };
        while let Tree::Apply { fun, .. } | Tree::TypeApply { fun, .. } = *l.tpd.tree(call) {
            call = fun;
        }
        let method = l.tpd.sym(call).filter(|&m| !has(l.u, m, MACRO))?;
        let library = l.u.source_path(method);
        let parts = l.tpd.items(bindings).iter().copied().chain([expansion]).collect();
        library.is_some().then(|| (Place { library, ..self.clone() }, parts))
    }
}
