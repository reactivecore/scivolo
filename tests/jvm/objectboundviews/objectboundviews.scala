// A number is not boxed for a type variable bounded by `AnyRef`: the next extension, overload or
// conversion takes it. Where the bound says more, or for Java's methods, it is boxed.
import scala.language.implicitConversions

object Ops {
  extension [T <: AnyRef](a: T) {
    def direct: String = "ref"
    def +++(b: T): String = "ref"
    def +:(b: T): String = "ref"
    def typed[U](u: U): String = "ref"
    def converted: String = "ref"
  }
  extension [T <: AnyRef | Null](a: T) def nullable: String = "ref"
  extension [T <: AnyRef](a: T | Null) def orNull: String = "ref"
  extension [T <: AnyRef, U <: AnyRef](a: T & U) def both: String = "ref"
  extension [T <: AnyRef, U <: AnyRef](a: T | U) def either: String = "ref"
  extension [T <: AnyRef, U <: T](a: U) def indirect: String = "ref"
  extension [T <: Serializable](a: T) def serializable: String = "boxed"
  extension [T <: Integer](a: T) def integer: String = "boxed"
  extension [T <: Matchable & AnyRef](a: T) def intersected: String = "boxed"
}

given ints: AnyRef with {
  extension (a: Int) {
    def direct: String = "int"
    def +++(b: Int): String = "int"
    def +:(b: Int): String = "int"
    def typed[U](u: U): String = "int"
    def nullable: String = "int"
    def orNull: String = "int"
    def both: String = "int"
    def either: String = "int"
    def indirect: String = "int"
    def serializable: String = "int"
    def integer: String = "int"
    def intersected: String = "int"
  }
  extension (a: Boolean) def direct: String = "boolean"
  extension (a: Unit) def direct: String = "unit"
}

class Converted(i: Int) { def converted: String = "converted" + i; override def toString: String = converted }
given Conversion[Int, Converted] = Converted(_)

def over[T <: AnyRef](a: T): String = "ref"
def over(a: Long): String = "long"

def number[T <: Number](a: T): T = a
def comparable[T <: AnyRef & Comparable[T]](a: T): T = a
def lower[T >: Integer <: AnyRef](a: T): T = a
def element[T <: AnyRef](list: List[T], a: T): T = a
def ref[T <: AnyRef](a: T): T = a
def any[T <: Matchable](a: T): T = a
def objects[T <: Matchable & Object, U <: T](a: T, b: U): String = s"$a $b"

object objectboundviews {
  import Ops.*

  def main(args: Array[String]): Unit = {
    println(s"${1.direct} ${true.direct} ${().direct} ${"s".direct}")
    println(s"${1 +++ 2} ${1 +: 2} ${1.typed[String]("a")} ${1.converted}")
    println(s"${1.nullable} ${1.orNull} ${1.both} ${1.either} ${1.indirect}")
    println(s"${1.serializable} ${1.integer} ${1.intersected} ${objects("s", 8)}")
    println(s"${over(1)} ${over("s")}")
    println(s"${number(1)} ${comparable(2)} ${lower(3)} ${element(List[Integer](1), 4)} ${ref[Integer](5)} ${any(6)}")
    val expected: Integer = ref(7)
    println(expected)
    println(s"${java.util.Optional.of(1)} ${java.util.Arrays.asList(1, 2)} ${java.util.Objects.requireNonNull(3)}")
  }
}
