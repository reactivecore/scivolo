//! The attributes of classes, members and code (JVMS §4.7) as parts labelled by name.

use classfile::Bytes;

use super::annotations::{annotations, element, parameter_annotations};
use super::code::code;
use super::constants::Constants;
use super::frames::frames;
use crate::tree::Part;

/// The attributes kept undecoded that hold no pool indexes: dotty's `TASTY` (a UUID) and
/// `Scala` (empty), and `SourceDebugExtension` (JVMS §4.7.11).
const WITHOUT_INDEXES: [&str; 3] = ["TASTY", "Scala", "SourceDebugExtension"];

/// Decodes attribute `name` with `body`: the entries of the attributes the JVM defines and
/// Scala compilers write, an unknown one's length and bytes in hex.
pub fn attribute(name: &str, body: &[u8], c: &Constants) -> Result<Part, String> {
    if name == "Code" {
        return code(body, c);
    }
    let b = &mut Bytes::new(body, 0);
    let entries = match name {
        "ConstantValue" => vec![c.text(b.u2()?)?],
        "Signature" | "SourceFile" => vec![c.utf8(b.u2()?)?],
        "NestHost" => vec![c.class(b.u2()?)?],
        "Exceptions" | "NestMembers" | "PermittedSubclasses" => each(b, |b| c.class(b.u2()?))?,
        "InnerClasses" => each(b, |b| {
            let (inner, outer, simple) = (c.class(b.u2()?)?, c.class(b.u2()?)?, c.utf8(b.u2()?)?);
            Ok(format!("{inner} {outer} {simple} {:#06x}", b.u2()?))
        })?,
        "EnclosingMethod" => {
            let class = c.class(b.u2()?)?;
            let method = b.u2()?;
            vec![format!("{class} {}", if method == 0 { "-".into() } else { c.text(method)? })]
        }
        "LineNumberTable" => each(b, |b| {
            let pc = b.u2()?;
            Ok(format!("line {}: {pc}", b.u2()?))
        })?,
        "LocalVariableTable" | "LocalVariableTypeTable" => each(b, |b| {
            let (start, length, name, descriptor) = (b.u2()?, b.u2()?, c.utf8(b.u2()?)?, c.utf8(b.u2()?)?);
            Ok(format!("{start} {length} {} {name} {descriptor}", b.u2()?))
        })?,
        "MethodParameters" => (0..b.u1()?)
            .map(|_| Ok(format!("{} {:#06x}", c.utf8(b.u2()?)?, b.u2()?)))
            .collect::<Result<_, String>>()?,
        "BootstrapMethods" => return Ok(Part::with(name, c.bootstraps.clone())),
        "RuntimeVisibleAnnotations" | "RuntimeInvisibleAnnotations" => annotations(b, c)?,
        "RuntimeVisibleParameterAnnotations" | "RuntimeInvisibleParameterAnnotations" => {
            parameter_annotations(b, c)?
        }
        "AnnotationDefault" => vec![element(b, c)?],
        "StackMapTable" => return Ok(Part::with(name, frames(body, c)?)),
        "Deprecated" | "Synthetic" => Vec::new(),
        "Scala3InlineInfo" => inline_info(b, c)?,
        _ => return Ok(unknown(name, body, c)),
    };
    if !b.done() {
        return Ok(unknown(name, body, c));
    }
    Ok(Part::with(name, entries))
}

/// Decodes dotty's `Scala3InlineInfo` attribute (`InlineInfoAttribute.write`): its version and
/// flags, its SAM's name and descriptor, and each method's name, descriptor and flags.
fn inline_info(b: &mut Bytes, c: &Constants) -> Result<Vec<String>, String> {
    let (version, flags) = (b.u1()?, b.u1()?);
    let mut out = vec![format!("version {version} flags {flags:#04x}")];
    if flags & INLINE_INFO_SAM != 0 {
        out.push(format!("sam {}{}", c.utf8(b.u2()?)?, c.utf8(b.u2()?)?));
    }
    out.extend(each(b, |b| Ok(format!("{}{} {:#04x}", c.utf8(b.u2()?)?, c.utf8(b.u2()?)?, b.u1()?)))?);
    Ok(out)
}

/// The flag of `Scala3InlineInfo` that tells a SAM's name and descriptor follow.
const INLINE_INFO_SAM: u8 = 4;

/// Decodes a count of two bytes and that many items with `item`.
fn each(
    b: &mut Bytes,
    mut item: impl FnMut(&mut Bytes) -> Result<String, String>,
) -> Result<Vec<String>, String> {
    (0..b.u2()?).map(|_| item(b)).collect()
}

/// An attribute this module does not decode, or with bytes after its content: its length and its
/// bytes in hex; one that may hold pool indexes marks the pool for the tree.
fn unknown(name: &str, body: &[u8], c: &Constants) -> Part {
    if !WITHOUT_INDEXES.contains(&name) {
        c.undecoded.set(true);
    }
    let hex: String = body.iter().map(|b| format!("{b:02x}")).collect();
    Part::with(name, vec![format!("length {}", body.len()), hex])
}
