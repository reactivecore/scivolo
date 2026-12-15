//! Annotations (JVMS §4.7.16) and their element values as text.

use classfile::Bytes;

use super::constants::Constants;

/// Decodes a count and that many annotations at the cursor.
pub fn annotations(b: &mut Bytes, c: &Constants) -> Result<Vec<String>, String> {
    (0..b.u2()?).map(|_| annotation(b, c)).collect()
}

/// Decodes the annotations of each parameter of a parameter annotations attribute, as entries
/// `param N: annotation`.
pub fn parameter_annotations(b: &mut Bytes, c: &Constants) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for param in 0..b.u1()? {
        let annotations = annotations(b, c)?;
        out.push(format!("param {param}: {} annotations", annotations.len()));
        out.extend(annotations.into_iter().map(|a| format!("param {param}: {a}")));
    }
    Ok(out)
}

/// Decodes an annotation, e.g. `Lscala/annotation/internal/SourceFile;(path="A.scala")`.
fn annotation(b: &mut Bytes, c: &Constants) -> Result<String, String> {
    let descriptor = c.utf8(b.u2()?)?;
    let elements = (0..b.u2()?).map(|_| {
        let name = c.utf8(b.u2()?)?;
        Ok(format!("{name}={}", element(b, c)?))
    });
    Ok(format!("{descriptor}({})", elements.collect::<Result<Vec<_>, String>>()?.join(", ")))
}

/// Decodes an element value: a constant, enum constant, class, annotation or array.
pub fn element(b: &mut Bytes, c: &Constants) -> Result<String, String> {
    let tag = b.u1()?;
    Ok(match tag {
        b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' | b's' => {
            format!("{}:{}", char::from(tag), c.text(b.u2()?)?)
        }
        b'e' => format!("enum {}.{}", c.utf8(b.u2()?)?, c.utf8(b.u2()?)?),
        b'c' => format!("class {}", c.utf8(b.u2()?)?),
        b'@' => annotation(b, c)?,
        b'[' => {
            let values = (0..b.u2()?).map(|_| element(b, c)).collect::<Result<Vec<_>, String>>()?;
            format!("[{}]", values.join(", "))
        }
        _ => return Err(format!("element value tag {tag}")),
    })
}
