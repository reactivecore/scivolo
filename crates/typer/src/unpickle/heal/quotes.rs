use names::tpnme;
use tasty::{Kind, SymbolId, Universe};

/// The methods a quote, splice and type quote call, and the class `scala.quoted.Type`.
pub struct Quotes {
    pub quote: SymbolId,
    pub splice: SymbolId,
    pub type_of: SymbolId,
    pub type_class: SymbolId,
}

impl Quotes {
    /// Finds the methods and class in `u`, `None` without `scala.quoted`.
    pub fn of(u: &mut Universe) -> Option<Quotes> {
        let runtime = module_class(u, "scala.quoted.runtime", tpnme::EXPR)?;
        let quoted = module_class(u, "scala.quoted", "Type")?;
        let type_ref = u.class_ref(tasty::defn::QUOTED_TYPE);
        let type_class = u.class_symbol(type_ref)?;
        Some(Quotes {
            quote: *u.decls_named(runtime, "quote").first()?,
            splice: *u.decls_named(runtime, "splice").first()?,
            type_of: *u.decls_named(quoted, "of").first()?,
            type_class,
        })
    }
}

/// The class of object `name` of package `pkg`.
fn module_class(u: &mut Universe, pkg: &str, name: &str) -> Option<SymbolId> {
    let pkg = u.package(pkg)?;
    let module = u.decls_named(pkg, name).into_iter().find(|&s| u.symbol(s).kind == Kind::Val)?;
    u.module_class(module)
}
