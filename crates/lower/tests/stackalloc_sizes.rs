//! The size `stackalloc` takes: the conversions it drops and how it widens the number.

mod snippet;

use snippet::lowered;

const SOURCE: &str = "import scala.scalanative.unsafe.*\nimport scala.scalanative.unsigned.*\n\
    import scala.scalanative.runtime.{Intrinsics, RawPtr, RawSize}\n\
    import scala.scalanative.runtime.Intrinsics.{castIntToRawSize, castIntToRawSizeUnsigned, castRawSizeToInt, unsignedOf}\n\
    object S {\n  \
      def uint(n: UInt): Ptr[Byte] = stackalloc[Byte](n)\n  \
      def ushort(n: UShort): Ptr[Byte] = stackalloc[Byte](n)\n  \
      def int(n: Int): RawPtr = Intrinsics.stackalloc[Byte](castIntToRawSize(n))\n  \
      def unsignedInt(n: Int): Ptr[Byte] = stackalloc[Byte](unsignedOf(n))\n  \
      def convertedInt(n: Int): Ptr[Byte] = stackalloc[Byte](n.toUSize)\n  \
      def convertedLong(n: Long): Ptr[Byte] = stackalloc[Byte](n.toUSize)\n  \
      def rawInt(n: Int): RawPtr = Intrinsics.stackalloc[Byte](castIntToRawSizeUnsigned(n))\n  \
      def rawLiteral(): RawPtr = Intrinsics.stackalloc[Byte](castIntToRawSizeUnsigned(16))\n  \
      def rawUSize(n: RawSize): Ptr[Byte] = stackalloc[Byte](unsignedOf(n))\n  \
      def narrowed(n: RawSize): RawPtr = Intrinsics.stackalloc[Byte](castIntToRawSize(castRawSizeToInt(n)))\n\
    }\n";

/// Shows the body of method `name` of `dump`.
fn body<'a>(dump: &'a str, name: &str) -> &'a str {
    let start = dump.find(&format!("def @S$::{name}(")).unwrap_or_else(|| panic!("no {name} in\n{dump}"));
    let end = dump[start..].find("\n}").map_or(dump.len(), |i| start + i);
    &dump[start..end]
}

/// Lists the size conversions of method `name` of `dump`, in order.
fn conversions(dump: &str, name: &str) -> Vec<&'static str> {
    let body = body(dump, name);
    let found = body.lines().filter_map(|l| ["zsizecast", "ssizecast"].into_iter().find(|c| l.contains(c)));
    found.collect()
}

#[test]
fn unsigned_sizes_are_widened_with_zeros() {
    let Some(dump) = lowered(SOURCE, "S$") else { return };
    for name in ["uint", "ushort", "unsignedInt", "convertedInt", "rawInt"] {
        assert_eq!(conversions(&dump, name), ["zsizecast"], "{name}:\n{}", body(&dump, name));
    }
    for name in ["int", "convertedLong"] {
        assert_eq!(conversions(&dump, name), ["ssizecast"], "{name}:\n{}", body(&dump, name));
    }
}

#[test]
fn conversions_that_keep_the_size_are_dropped_and_narrowing_ones_kept() {
    let Some(dump) = lowered(SOURCE, "S$") else { return };
    assert!(body(&dump, "rawLiteral").contains("stackalloc[byte] size 16"), "{}", body(&dump, "rawLiteral"));
    assert_eq!(conversions(&dump, "rawUSize"), Vec::<&str>::new(), "{}", body(&dump, "rawUSize"));
    assert_eq!(conversions(&dump, "narrowed"), ["ssizecast", "ssizecast"], "{}", body(&dump, "narrowed"));
}
