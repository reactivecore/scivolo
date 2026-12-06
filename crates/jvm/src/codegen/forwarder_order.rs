// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeHelpers.scala
//   compiler/src/dotty/tools/dotc/core/Signature.scala
//! dotty's order of static forwarders (`sortedMembersBasedOnFlags`): by name, then by erased
//! signature (`Signature.lexicographicOrdering`).

use names::name_order::{NameKey, qualified_key};
use std::cmp::Ordering;

/// The Scala names of the JVM's primitive descriptors, as erased signatures name them.
const PRIMITIVES: [(char, &str); 9] = [
    ('Z', "scala.Boolean"),
    ('B', "scala.Byte"),
    ('C', "scala.Char"),
    ('S', "scala.Short"),
    ('I', "scala.Int"),
    ('J', "scala.Long"),
    ('F', "scala.Float"),
    ('D', "scala.Double"),
    ('V', "scala.Unit"),
];

/// Compares two forwarders, each the key of its source name (`name_key`) and its descriptor, as
/// dotty orders them: by name (`NameOrdering`), then parameter types, then result type, each by
/// its full name.
pub fn compare(a: (&NameKey, &str), b: (&NameKey, &str)) -> Ordering {
    let (pa, pb) = (signature_names(a.1), signature_names(b.1));
    let (ra, rb) = (pa.len().saturating_sub(1), pb.len().saturating_sub(1));
    a.0.cmp(b.0)
        .then_with(|| keys(&pa[..ra]).cmp(&keys(&pb[..rb])))
        .then_with(|| keys(&pa[ra..]).cmp(&keys(&pb[rb..])))
}

fn keys(names: &[String]) -> Vec<NameKey<'_>> {
    names.iter().map(|n| qualified_key(n)).collect()
}

/// The full names of the parameter types of method descriptor `desc`, then of its result type;
/// an array's is its element's with `[]`.
fn signature_names(desc: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = desc.chars().filter(|&c| c != '(' && c != ')').peekable();
    while chars.peek().is_some() {
        let mut dims = 0;
        while chars.next_if_eq(&'[').is_some() {
            dims += 1;
        }
        let mut name = match chars.next() {
            Some('L') => {
                chars.by_ref().take_while(|&c| c != ';').map(|c| if c == '/' { '.' } else { c }).collect()
            }
            Some(c) => PRIMITIVES.iter().find(|p| p.0 == c).map_or(String::new(), |p| p.1.to_owned()),
            None => String::new(),
        };
        name.push_str(&"[]".repeat(dims));
        out.push(name);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use names::name_order::name_key;

    #[test]
    fn overloads_by_parameter_then_result_names() {
        let (should, v, sum) = (name_key("should"), name_key("v"), name_key("sum"));
        let mut descs =
            ["(Ljava/lang/Object;I)Ljava/lang/String;", "(Ljava/lang/Object;Z)Ljava/lang/String;"];
        descs.sort_by(|a, b| compare((&should, a), (&should, b)));
        assert_eq!(descs[0], "(Ljava/lang/Object;Z)Ljava/lang/String;");
        let mut descs = ["()Ljava/lang/String;", "()Lscala/collection/immutable/List;"];
        descs.sort_by(|a, b| compare((&v, a), (&v, b)));
        assert_eq!(descs[0], "()Lscala/collection/immutable/List;");
        let mut descs = ["(Lscala/collection/immutable/Seq;)I", "([I)I"];
        descs.sort_by(|a, b| compare((&sum, a), (&sum, b)));
        assert_eq!(descs[0], "([I)I");
    }
}
