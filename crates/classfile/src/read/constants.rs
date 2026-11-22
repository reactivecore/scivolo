//! The constant pool of a class file read (JVMS §4.4).

use super::Bytes;

/// The value of a field's `ConstantValue` attribute (JVMS §4.7.2); floating-point values by
/// their bits.
#[derive(Clone, Debug, PartialEq)]
pub enum ConstantValue {
    Int(i32),
    Long(i64),
    Float(u32),
    Double(u64),
    String(String),
}

/// The constant pool's `Utf8` texts with whether each is exact, the `Utf8` index of each `Class`
/// entry and the values of the entries a `ConstantValue` may name, by index; a `String`'s as its
/// `Utf8` index.
#[derive(Default)]
pub struct Constants {
    utf8: Vec<Option<(String, bool)>>,
    class: Vec<Option<u16>>,
    values: Vec<Option<(u8, u64)>>,
}

impl Constants {
    /// The value of entry `i`, which a `ConstantValue` attribute names.
    pub fn value(&self, i: u16) -> Result<ConstantValue, String> {
        let Some(&Some((tag, bits))) = self.values.get(usize::from(i)) else {
            return Err(format!("constant {i} is no value"));
        };
        Ok(match tag {
            3 => ConstantValue::Int(bits as u32 as i32),
            4 => ConstantValue::Float(bits as u32),
            5 => ConstantValue::Long(bits as i64),
            6 => ConstantValue::Double(bits),
            _ => match self.utf8.get(bits as usize) {
                Some(Some((s, true))) => ConstantValue::String(s.clone()),
                _ => return Err(format!("constant {i} is no exact String")),
            },
        })
    }

    /// The text of `Utf8` entry `i`.
    pub fn utf8(&self, i: u16) -> Result<String, String> {
        let text = self.utf8.get(usize::from(i)).cloned().flatten();
        text.map(|(s, _)| s).ok_or_else(|| format!("constant {i} is no Utf8"))
    }

    /// The name of `Class` entry `i`, none for 0.
    pub fn class(&self, i: u16) -> Result<Option<String>, String> {
        if i == 0 {
            return Ok(None);
        }
        let name = self.class.get(usize::from(i)).copied().flatten();
        self.utf8(name.ok_or_else(|| format!("constant {i} is no Class"))?).map(Some)
    }
}

/// Reads the constant pool at the cursor.
pub fn constants(b: &mut Bytes) -> Result<Constants, String> {
    let count = usize::from(b.u2()?);
    let mut c = Constants { utf8: vec![None; count], class: vec![None; count], values: vec![None; count] };
    let mut i = 1;
    while i < count {
        let tag = b.take(1)?[0];
        let skipped = match tag {
            1 => {
                let n = usize::from(b.u2()?);
                c.utf8[i] = Some(crate::modified_utf8::decode(b.take(n)?));
                0
            }
            7 => {
                c.class[i] = Some(b.u2()?);
                0
            }
            3 | 4 => {
                c.values[i] = Some((tag, u64::from(b.u4()?)));
                0
            }
            5 | 6 => {
                c.values[i] = Some((tag, u64::from(b.u4()?) << 32 | u64::from(b.u4()?)));
                0
            }
            8 => {
                c.values[i] = Some((tag, u64::from(b.u2()?)));
                0
            }
            16 | 19 | 20 => 2,
            15 => 3,
            9 | 10 | 11 | 12 | 17 | 18 => 4,
            _ => return Err(format!("constant tag {tag}")),
        };
        b.take(skipped)?;
        i += if matches!(tag, 5 | 6) { 2 } else { 1 };
    }
    Ok(c)
}
