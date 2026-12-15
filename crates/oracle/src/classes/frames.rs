//! A `StackMapTable` attribute (JVMS §4.7.4) as text, one entry per frame as encoded.

use classfile::Bytes;

use super::constants::Constants;

/// The names of the verification types without operands, by tag.
const TYPES: [&str; 7] = ["top", "int", "float", "double", "long", "null", "uninitializedThis"];

/// Decodes the frames of `StackMapTable` attribute `body`, e.g. `append +12 [int, java/lang/String]`;
/// refuses bytes after them.
pub fn frames(body: &[u8], c: &Constants) -> Result<Vec<String>, String> {
    let mut b = Bytes::new(body, 0);
    let frames = (0..b.u2()?).map(|_| frame(&mut b, c)).collect::<Result<_, String>>()?;
    if !b.done() {
        return Err("bytes after the StackMapTable attribute".into());
    }
    Ok(frames)
}

fn frame(b: &mut Bytes, c: &Constants) -> Result<String, String> {
    let kind = b.u1()?;
    Ok(match kind {
        0..=63 => format!("same +{kind}"),
        64..=127 => format!("same_locals_1_stack_item +{} [{}]", kind - 64, vtype(b, c)?),
        247 => format!("same_locals_1_stack_item_extended +{} [{}]", b.u2()?, vtype(b, c)?),
        248..=250 => format!("chop {} +{}", 251 - kind, b.u2()?),
        251 => format!("same_frame_extended +{}", b.u2()?),
        252..=254 => {
            let delta = b.u2()?;
            format!("append +{delta} [{}]", vtypes(b, c, usize::from(kind - 251))?)
        }
        255 => {
            let delta = b.u2()?;
            let n = usize::from(b.u2()?);
            let locals = vtypes(b, c, n)?;
            let n = usize::from(b.u2()?);
            format!("full +{delta} locals [{locals}] stack [{}]", vtypes(b, c, n)?)
        }
        _ => return Err(format!("frame type {kind}")),
    })
}

fn vtypes(b: &mut Bytes, c: &Constants, n: usize) -> Result<String, String> {
    Ok((0..n).map(|_| vtype(b, c)).collect::<Result<Vec<_>, String>>()?.join(", "))
}

fn vtype(b: &mut Bytes, c: &Constants) -> Result<String, String> {
    let tag = b.u1()?;
    Ok(match tag {
        7 => c.class(b.u2()?)?,
        8 => format!("uninitialized {}", b.u2()?),
        _ => TYPES.get(usize::from(tag)).ok_or_else(|| format!("verification type {tag}"))?.to_string(),
    })
}
