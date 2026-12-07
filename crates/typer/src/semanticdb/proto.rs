// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/internal/SemanticdbOutputStream.scala

/// The wire type of a varint field.
const VARINT: u32 = 0;

/// The wire type of a length-delimited field: a string or a nested message.
const LENGTH_DELIMITED: u32 = 2;

/// The bits of a field tag that hold the wire type.
const TAG_TYPE_BITS: u32 = 3;

/// The protobuf encoding of one message, written field by field in the order of the calls.
#[derive(Default)]
pub struct Message {
    bytes: Vec<u8>,
}

impl Message {
    /// Writes enum field `number` with value `value`, as dotty's `writeEnum`; nothing for 0.
    pub fn enumeration(&mut self, number: u32, value: i32) {
        if value != 0 {
            self.tag(number, VARINT);
            self.varint(i64::from(value) as u64);
        }
    }

    /// Writes string field `number` with value `value`; nothing for an empty one.
    pub fn string(&mut self, number: u32, value: &str) {
        if !value.is_empty() {
            self.delimited(number, value.as_bytes());
        }
    }

    /// Writes field `number` holding message `message`, also an empty one.
    pub fn message(&mut self, number: u32, message: &Message) {
        self.delimited(number, &message.bytes);
    }

    /// Returns the bytes written.
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// Writes length-delimited field `number` holding `bytes`.
    fn delimited(&mut self, number: u32, bytes: &[u8]) {
        self.tag(number, LENGTH_DELIMITED);
        self.varint(bytes.len() as u64);
        self.bytes.extend_from_slice(bytes);
    }

    /// Writes the tag of field `number` of wire type `wire_type`.
    fn tag(&mut self, number: u32, wire_type: u32) {
        self.varint(u64::from((number << TAG_TYPE_BITS) | wire_type));
    }

    /// Writes `value` in seven-bit groups, the lowest first, each but the last with its high bit set.
    fn varint(&mut self, mut value: u64) {
        while value >= 0x80 {
            self.bytes.push((value as u8 & 0x7f) | 0x80);
            value >>= 7;
        }
        self.bytes.push(value as u8);
    }
}

#[cfg(test)]
mod tests {
    use super::Message;

    #[test]
    fn writes_fields_as_protobuf() {
        let mut inner = Message::default();
        inner.enumeration(1, 4);
        inner.enumeration(2, 0);
        inner.string(3, "");
        inner.string(11, &"x".repeat(200));
        let mut outer = Message::default();
        outer.message(1, &inner);
        outer.enumeration(10, -1);
        let bytes = outer.into_bytes();
        assert_eq!(bytes[..8], [0x0a, 0xcd, 0x01, 0x08, 0x04, 0x5a, 0xc8, 0x01]);
        assert_eq!(
            bytes[bytes.len() - 11..],
            [0x50, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01]
        );
    }
}
