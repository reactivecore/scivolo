use crate::{ACC_ABSTRACT, ACC_FINAL, read_raw};
use std::collections::BTreeSet;

/// The size of an entry of `InnerClasses` (JVMS §4.7.6) and where its flags are in it.
const ENTRY: usize = 8;
const FLAGS_AT: usize = 6;

/// The size of an attribute before its body: its name and length.
const ATTRIBUTE_HEADER: usize = 6;

/// Marks each of the `enums`, by internal name, that the `InnerClasses` attribute of class file
/// `bytes` lists as abstract and not final, as dotty writes a sealed Java enum; refuses a malformed
/// class file.
pub fn seal_enums(bytes: &mut [u8], enums: &BTreeSet<String>) -> Result<(), String> {
    let class = read_raw(bytes)?;
    let u2 = |bytes: &[u8], at: usize| u16::from_be_bytes([bytes[at], bytes[at + 1]]);
    let mut at = bytes.len();
    for attribute in class.attributes.iter().rev() {
        at -= attribute.body.len();
        if attribute.name == "InnerClasses" {
            for entry in (at + 2..at + attribute.body.len()).step_by(ENTRY) {
                if enums.contains(&class.pool.read_class(u2(bytes, entry))?) {
                    let flags = u2(bytes, entry + FLAGS_AT) & !ACC_FINAL | ACC_ABSTRACT;
                    bytes[entry + FLAGS_AT..entry + ENTRY].copy_from_slice(&flags.to_be_bytes());
                }
            }
        }
        at -= ATTRIBUTE_HEADER;
    }
    Ok(())
}
