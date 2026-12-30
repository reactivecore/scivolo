// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Constants.scala
//! Literal constants, printed as Java prints them (dotty's `Constant.stringValue`).

use names::tpnme;

#[derive(Clone, PartialEq, Debug)]
pub enum Constant {
    Unit,
    Boolean(bool),
    Byte(i8),
    Short(i16),
    Char(u16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    /// A string in UTF-16 units.
    String(Box<[u16]>),
    Null,
}

impl Constant {
    /// The tag name dotty's `Constants` uses.
    pub fn tag(&self) -> &'static str {
        match self {
            Constant::Unit => tpnme::UNIT,
            Constant::Boolean(_) => tpnme::BOOLEAN,
            Constant::Byte(_) => tpnme::BYTE,
            Constant::Short(_) => tpnme::SHORT,
            Constant::Char(_) => tpnme::CHAR,
            Constant::Int(_) => tpnme::INT,
            Constant::Long(_) => tpnme::LONG,
            Constant::Float(_) => tpnme::FLOAT,
            Constant::Double(_) => tpnme::DOUBLE,
            Constant::String(_) => tpnme::STRING,
            Constant::Null => tpnme::NULL,
        }
    }

    /// The value as Java's `String.valueOf` writes it, in UTF-16 units.
    pub fn string_value(&self) -> Vec<u16> {
        let s = match self {
            Constant::Unit => "()".to_string(),
            Constant::Boolean(b) => b.to_string(),
            Constant::Byte(b) => b.to_string(),
            Constant::Short(s) => s.to_string(),
            Constant::Char(c) => return vec![*c],
            Constant::Int(i) => i.to_string(),
            Constant::Long(l) => l.to_string(),
            Constant::Float(f) => names::java_floats::float_text(*f),
            Constant::Double(d) => names::java_floats::double_text(*d),
            Constant::String(s) => return s.to_vec(),
            Constant::Null => "null".to_string(),
        };
        s.encode_utf16().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Constant;

    fn show(c: Constant) -> String {
        String::from_utf16(&c.string_value()).unwrap()
    }

    #[test]
    fn floats_print_as_in_java() {
        assert_eq!(show(Constant::Double(1.0)), "1.0");
        assert_eq!(show(Constant::Double(1e7)), "1.0E7");
        assert_eq!(show(Constant::Double(0.001)), "0.001");
        assert_eq!(show(Constant::Double(1.5e-4)), "1.5E-4");
        assert_eq!(show(Constant::Double(123.456)), "123.456");
        assert_eq!(show(Constant::Float(0.1)), "0.1");
        assert_eq!(show(Constant::Float(3.4028235e38)), "3.4028235E38");
        assert_eq!(show(Constant::Double(-2.5)), "-2.5");
    }
}
