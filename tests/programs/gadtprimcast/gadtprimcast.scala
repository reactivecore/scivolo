// A generic value returned as a primitive in a case whose GADT bounds make it one, and back.
sealed trait Tag[A]
case object IntTag extends Tag[Int]
case object BoolTag extends Tag[Boolean]
case object LongTag extends Tag[Long]
case object DoubleTag extends Tag[Double]
case object CharTag extends Tag[Char]
case object StrTag extends Tag[String]

sealed trait Box[A]
final case class IntBox(i: Int) extends Box[Int]
final case class Nest[A](inner: Box[A]) extends Box[A]

type Wide[X] = X match
  case Int => Long

def direct[T](tag: Tag[T], t: T): Int = tag match
  case IntTag => t
  case StrTag => t.length
  case _      => -1

def asBool[T](tag: Tag[T], t: T): Boolean = tag match
  case BoolTag => t
  case _       => false

def asLong[T](tag: Tag[T], t: T): Long = tag match
  case LongTag => t
  case _       => -1L

def asDouble[T](tag: Tag[T], t: T): Double = tag match
  case DoubleTag => t
  case _         => -1.0

def asChar[T](tag: Tag[T], t: T): Char = tag match
  case CharTag => t
  case _       => '?'

def fromInt[T](tag: Tag[T], i: Int): T = tag match
  case IntTag => i
  case StrTag => i.toString
  case _      => ???

def nested[T](b: Box[T], t: T): Int = b match
  case IntBox(i)       => i + t
  case Nest(IntBox(i)) => i * t
  case Nest(_)         => 0

def wide[T](tag: Tag[T], w: Wide[T]): Long = tag match
  case IntTag => w
  case _      => 0L

@main def gadtprimcast(): Unit =
  println(direct(IntTag, 41) + direct(StrTag, "ab"))
  println(asBool(BoolTag, true))
  println(asLong(LongTag, 1L << 40))
  println(asDouble(DoubleTag, 1.5))
  println(asChar(CharTag, 'x'))
  println(fromInt(IntTag, 5) + 1)
  println(fromInt(StrTag, 5) + "!")
  println(nested(IntBox(3), 4))
  println(nested(Nest(IntBox(3)), 4))
  println(wide(IntTag, 9L))
