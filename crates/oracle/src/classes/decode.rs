//! A class file as a structural tree: a `header` part, its fields, methods and attributes in
//! file order, all pool indexes resolved.

use classfile::{RawMember, read_raw};

use super::attributes::attribute;
use super::constants::Constants;
use crate::tree::Part;

/// Decodes class file `bytes` into its tree; refuses a malformed one.
pub fn decode(bytes: &[u8]) -> Result<Part, String> {
    let class = read_raw(bytes)?;
    let bootstraps = class.attributes.iter().find(|a| a.name == "BootstrapMethods");
    let c = Constants::new(&class.pool, bootstraps.map(|a| a.body.as_slice()))?;
    let header = vec![
        format!("version {}.{}", class.major, class.minor),
        format!("flags {:#06x}", class.access),
        format!("this {}", class.name),
        format!("super {}", class.superclass.as_deref().unwrap_or("-")),
        format!("interfaces {}", class.interfaces.join(", ")),
    ];
    let mut parts = vec![Part::with("header", header)];
    for (kind, members) in [("field", &class.fields), ("method", &class.methods)] {
        for m in members {
            parts.push(member(kind, m, &c)?);
        }
    }
    for a in &class.attributes {
        parts.push(attribute(&a.name, &a.body, &c)?);
    }
    if c.undecoded.get() {
        parts.push(pool(&c));
    }
    Ok(Part { label: String::new(), entries: Vec::new(), parts })
}

/// Formats the constant pool by index, for the attributes kept undecoded with pool indexes.
fn pool(c: &Constants) -> Part {
    let entries = (1..=c.pool.entries().len())
        .map(|i| {
            let i = i as u16;
            format!("#{i} {}", c.text(i).unwrap_or_else(|e| e))
        })
        .collect();
    Part::with("constant pool", entries)
}

/// Decodes a field or method, labelled e.g. `method f(I)V`, with its flags and attributes.
fn member(kind: &str, m: &RawMember, c: &Constants) -> Result<Part, String> {
    let label = match kind {
        "method" => format!("method {}{}", m.name, m.descriptor),
        _ => format!("{kind} {}:{}", m.name, m.descriptor),
    };
    let parts = m.attributes.iter().map(|a| attribute(&a.name, &a.body, c)).collect::<Result<_, _>>()?;
    Ok(Part { label, entries: vec![format!("flags {:#06x}", m.access)], parts })
}
