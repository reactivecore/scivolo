object Names:
  sealed abstract class Name(val encoded: String):
    type ThisName <: Name
    def compareTo(that: ThisName): Int = encoded.compareTo(that.encoded)

  final class FieldName(val className: ClassName) extends Comparable[FieldName]:
    def compareTo(that: FieldName): Int = this.className.compareTo(that.className)

  final class ClassName(encoded: String) extends Name(encoded) with Comparable[ClassName]:
    type ThisName = ClassName

@main def forwardcompare(): Unit =
  import Names.*
  println(FieldName(ClassName("a")).compareTo(FieldName(ClassName("b"))))
