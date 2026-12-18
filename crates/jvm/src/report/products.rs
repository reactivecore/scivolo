//! The files a run writes, as the report's `class` and `main` records name them.

use crate::{ClassBytes, MAIN_DESCRIPTOR, NonLocal};

/// A file a run wrote: its path from the output root, the binary name of its class (`p.O$C`),
/// the index of its source among the run's files, what Zinc knows of its class, and whether the
/// class has a `public static void main(String[])`.
pub struct Product<'a> {
    pub path: String,
    pub binary: String,
    pub source: usize,
    pub non_local: Option<&'a NonLocal>,
    pub main: bool,
}

/// Lists the products of class files `classes`, in their order.
pub fn products(classes: &[ClassBytes]) -> Vec<Product<'_>> {
    classes.iter().map(product).collect()
}

/// The product of class file `c`.
fn product(c: &ClassBytes) -> Product<'_> {
    Product {
        path: format!("{}.class", c.name),
        binary: c.name.replace('/', "."),
        source: c.source,
        non_local: c.non_local.as_ref(),
        main: has_main(&c.bytes),
    }
}

/// Determines whether class file `bytes` has a `public static void main(String[])`.
fn has_main(bytes: &[u8]) -> bool {
    let wanted = classfile::ACC_PUBLIC | classfile::ACC_STATIC;
    let Ok(class) = classfile::read(bytes) else { return false };
    class
        .methods
        .iter()
        .any(|m| m.name == names::nme::MAIN && m.descriptor == MAIN_DESCRIPTOR && m.access & wanted == wanted)
}
