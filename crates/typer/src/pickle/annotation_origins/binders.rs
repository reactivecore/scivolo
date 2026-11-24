//! The origins of the types of closures and of pattern variables without a type.

use super::AnnotationOrigins;
use crate::tpd::{TNodeId, Tpd, Tree as T};

impl AnnotationOrigins {
    /// Records, of closure `t`, its function type tree as given by its method, and of match `t`,
    /// each case's pattern variable without a type (`case op =>`) as typed by the selector.
    pub fn add_closure_or_case_binders(&mut self, tpd: &Tpd, t: TNodeId) {
        match *tpd.tree(t) {
            T::Closure { meth, tpt: Some(tpt), .. } => {
                self.rhs_of.insert(tpt, meth);
            }
            T::Match { selector: Some(selector), cases, .. } => {
                for &c in tpd.items(cases) {
                    let T::CaseDef { pat, .. } = *tpd.tree(c) else { continue };
                    if let (T::Bind { body, .. }, Some(sym)) = (tpd.tree(pat), tpd.sym(pat))
                        && matches!(tpd.tree(*body), T::Ident { .. })
                    {
                        self.selector_of.insert(sym, selector);
                    }
                }
            }
            _ => {}
        }
    }
}
