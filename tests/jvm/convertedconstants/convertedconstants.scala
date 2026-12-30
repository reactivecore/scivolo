import scala.annotation.StaticAnnotation
import scala.language.implicitConversions

// Constants converted to parameters that are inline or annotated, or whose type parameters are
// bounded through other ones, each beside a conversion of anything.

class ann extends StaticAnnotation

class Inlined(val s: String)

trait LowInlined {
  implicit def any(x: Any): Inlined = Inlined("any")
}

object Inlined extends LowInlined {
  implicit inline def fromLong(inline x: Long): Inlined = Inlined("long" + x)
}

class Annotated(val s: String)

trait LowAnnotated {
  implicit def any(x: Any): Annotated = Annotated("any")
}

object Annotated extends LowAnnotated {
  implicit def fromLong(x: Long @ann): Annotated = Annotated("long" + x)
}

class Above[A](val s: Any)

trait LowAbove {
  implicit def any[A](x: Any): Above[A] = Above("any")
}

object Above extends LowAbove {
  implicit def of[A, B >: A](a: A)(using DummyImplicit): Above[B] = Above(a)
}

class Between[A](val s: Any)

trait LowBetween {
  implicit def any[A](x: Any): Between[A] = Between("any")
}

object Between extends LowBetween {
  implicit def of[A <: B, C >: A <: B, B](a: A): Between[C] = Between(a)
}

// Receivers of the extension methods of a given.

trait Ops {
  extension [T <: Byte](x: T) def byte: Any = x
  extension [T <: Char](x: T)(using DummyImplicit) def char: Any = x
  extension [T <: U, U <: Float](x: T) def pair(u: U): Any = (x, u)
}

given Ops()

// A literal is no `Double` where the expected type is only bounded by it.

object Percents {
  opaque type Percent <: Double = Double

  object Percent {
    given fraction: Conversion[Double, Percent] = _ / 100
    given whole: Conversion[Int, Percent] = _.toDouble
  }
}

// A given of a constant type for a wider number.

object Ones {
  given one: 1 = 1
}

def wide(using x: Long): Long = x

def show(xs: Any*): Unit = println(xs.map(x => s"$x:${x.getClass.getSimpleName}").mkString(" "))

@main def convertedconstants(): Unit = {
  import Percents.Percent

  println(List[Inlined](1, 'c', 2L, 1.0f).map(_.s).mkString(" "))
  println(List[Annotated](1, 'c', 2L, 1.0f).map(_.s).mkString(" "))
  show((1: Above[Long]).s, ('c': Above[Int]).s, (1: Above[Byte]).s, (300: Above[Byte]).s, (1: Above[Any]).s)
  show((1: Between[Long]).s, ('c': Between[Double]).s, (1: Between[Int]).s)
  show(1.byte, (-3).byte, 97.char, 1.pair(2))
  val whole: Percent = 5
  val fraction: Percent = 5.0
  println(s"$whole $fraction")
  import Ones.given
  println(wide)
}
