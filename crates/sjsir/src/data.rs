//! Big-endian primitives as Java's `DataOutputStream` writes them and `ByteBuffer` reads them.

use crate::Error;

/// Largest byte length of a string in modified UTF-8 (`writeUTF`'s unsigned 16-bit length).
const MAX_UTF_LEN: usize = u16::MAX as usize;

/// Collects bytes as `java.io.DataOutputStream` writes them.
#[derive(Default)]
pub struct DataOut {
    pub bytes: Vec<u8>,
}

impl DataOut {
    /// Writes `b` as one byte.
    pub fn u8(&mut self, b: u8) {
        self.bytes.push(b);
    }

    /// Writes `b` as one byte, 1 for true and 0 for false.
    pub fn bool(&mut self, b: bool) {
        self.u8(u8::from(b));
    }

    /// Writes `v` as one signed byte.
    pub fn i8(&mut self, v: i8) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    /// Writes `v` as a big-endian 16-bit integer.
    pub fn i16(&mut self, v: i16) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    /// Writes `v` as a big-endian unsigned 16-bit integer.
    pub fn u16(&mut self, v: u16) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    /// Writes `v` as a big-endian 32-bit integer.
    pub fn i32(&mut self, v: i32) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    /// Writes a count or an index, which the format stores as a signed 32-bit integer.
    pub fn count(&mut self, n: usize) {
        self.i32(i32::try_from(n).expect("count exceeds the IR's 32-bit range"));
    }

    /// Writes `v` as a big-endian 64-bit integer.
    pub fn i64(&mut self, v: i64) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    /// Writes `Float.floatToIntBits(v)`, which folds every NaN into the canonical one.
    pub fn f32(&mut self, v: f32) {
        let bits = if v.is_nan() { f32::NAN.to_bits() } else { v.to_bits() };
        self.bytes.extend_from_slice(&bits.to_be_bytes());
    }

    /// Writes `Double.doubleToLongBits(v)`, which folds every NaN into the canonical one.
    pub fn f64(&mut self, v: f64) {
        let bits = if v.is_nan() { f64::NAN.to_bits() } else { v.to_bits() };
        self.bytes.extend_from_slice(&bits.to_be_bytes());
    }

    /// Appends `bytes` unchanged.
    pub fn raw(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    /// Writes UTF-16 code units as `writeUTF` does: a 16-bit length and modified UTF-8.
    pub fn utf(&mut self, units: impl Iterator<Item = u16> + Clone) -> Result<(), Error> {
        let len: usize = units.clone().map(utf_len).sum();
        if len > MAX_UTF_LEN {
            return Err(Error::StringTooLong);
        }
        self.u16(len as u16);
        for c in units {
            match utf_len(c) {
                1 => self.u8(c as u8),
                2 => self.raw(&[0xc0 | (c >> 6) as u8, 0x80 | (c & 0x3f) as u8]),
                _ => self.raw(&[
                    0xe0 | (c >> 12) as u8,
                    0x80 | ((c >> 6) & 0x3f) as u8,
                    0x80 | (c & 0x3f) as u8,
                ]),
            }
        }
        Ok(())
    }
}

fn utf_len(c: u16) -> usize {
    match c {
        0x0001..=0x007f => 1,
        0x0080..=0x07ff | 0 => 2,
        _ => 3,
    }
}

/// Reads big-endian values from a byte slice, refusing reads past its end.
pub struct DataIn<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> DataIn<'a> {
    /// Creates a reader positioned at the start of `bytes`.
    pub fn new(bytes: &'a [u8]) -> Self {
        DataIn { bytes, pos: 0 }
    }

    /// Reads the next `n` bytes, refusing a read past the end.
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.bytes.len());
        let end = end.ok_or(Error::Truncated)?;
        let slice = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        Ok(self.take(N)?.try_into().expect("slice has length N"))
    }

    /// Reads one byte as an unsigned integer.
    pub fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.array::<1>()?[0])
    }

    /// Reads one signed byte.
    pub fn i8(&mut self) -> Result<i8, Error> {
        Ok(i8::from_be_bytes(self.array()?))
    }

    /// Reads one byte as a boolean, true when it is not 0.
    pub fn bool(&mut self) -> Result<bool, Error> {
        Ok(self.u8()? != 0)
    }

    /// Reads a big-endian 16-bit integer.
    pub fn i16(&mut self) -> Result<i16, Error> {
        Ok(i16::from_be_bytes(self.array()?))
    }

    /// Reads a big-endian unsigned 16-bit integer.
    pub fn u16(&mut self) -> Result<u16, Error> {
        Ok(u16::from_be_bytes(self.array()?))
    }

    /// Reads a big-endian 32-bit integer.
    pub fn i32(&mut self) -> Result<i32, Error> {
        Ok(i32::from_be_bytes(self.array()?))
    }

    /// Reads a count or an index, refusing negative values.
    pub fn count(&mut self) -> Result<usize, Error> {
        let n = self.i32()?;
        usize::try_from(n).map_err(|_| Error::invalid(format!("negative count or index {n}")))
    }

    /// Reads a big-endian 64-bit integer.
    pub fn i64(&mut self) -> Result<i64, Error> {
        Ok(i64::from_be_bytes(self.array()?))
    }

    /// Reads a big-endian IEEE 754 single-precision float.
    pub fn f32(&mut self) -> Result<f32, Error> {
        Ok(f32::from_bits(u32::from_be_bytes(self.array()?)))
    }

    /// Reads a big-endian IEEE 754 double-precision float.
    pub fn f64(&mut self) -> Result<f64, Error> {
        Ok(f64::from_bits(u64::from_be_bytes(self.array()?)))
    }

    /// Reads a string written by `writeUTF` as UTF-16 code units.
    pub fn utf(&mut self) -> Result<Vec<u16>, Error> {
        let len = usize::from(self.u16()?);
        let bytes = self.take(len)?;
        let bad = || Error::invalid("malformed modified UTF-8 string");
        let cont = |b: u8| if b & 0xc0 == 0x80 { Ok(u16::from(b & 0x3f)) } else { Err(bad()) };
        let mut units = Vec::with_capacity(len);
        let mut i = 0;
        while i < len {
            let a = bytes[i];
            let unit = if a & 0x80 == 0 {
                i += 1;
                u16::from(a)
            } else if a & 0xe0 == 0xc0 && i + 1 < len {
                i += 2;
                (u16::from(a & 0x1f) << 6) | cont(bytes[i - 1])?
            } else if a & 0xf0 == 0xe0 && i + 2 < len {
                i += 3;
                (u16::from(a & 0x0f) << 12) | (cont(bytes[i - 2])? << 6) | cont(bytes[i - 1])?
            } else {
                return Err(bad());
            };
            units.push(unit);
        }
        Ok(units)
    }
}
