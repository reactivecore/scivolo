// Casts of null and of generic values to a value class: unboxed with a null check unless the
// cast value is already one of that class, as a GADT cast or a cast of a cast.
sealed trait Tag[A]
case object MeterTag extends Tag[Meter]
case object StrTag extends Tag[String]

final case class Meter(v: Double) extends AnyVal

def asMeter[T](tag: Tag[T], t: T): Meter = tag match
  case MeterTag => t
  case _        => Meter(-1)

def single[T](t: T): Meter = t.asInstanceOf[t.type & Meter]
def nested[T](t: T): Meter = { t.asInstanceOf[t.type & Meter] }.asInstanceOf[t.type & Meter]
def twice[T](t: T): Meter = t.asInstanceOf[Meter].asInstanceOf[Meter]
def viaObject[T](t: T): Meter = t.asInstanceOf[Meter].asInstanceOf[Object].asInstanceOf[Meter]
def generic[T](t: T): Meter = t.asInstanceOf[Meter]
def fromAny(x: Any): Meter = x.asInstanceOf[Meter]
def same(m: Meter): Meter = m.asInstanceOf[Meter]
def bounded[T <: Meter](t: T): Meter = t.asInstanceOf[Meter]
def array(x: Any): Array[Meter] = x.asInstanceOf[Array[Meter]]

def attempt(name: String)(body: => Any): Unit =
  try println(s"$name: $body")
  catch case e: Throwable => println(s"$name: ${e.getClass.getName}")

@main def vcnullcast(): Unit =
  val none = null.asInstanceOf[Meter]
  attempt("gadt")(asMeter(MeterTag, Meter(3.0)))
  attempt("gadt other")(asMeter(StrTag, "x"))
  attempt("gadt unboxed null")(asMeter(MeterTag, none))
  attempt("gadt null")(asMeter(MeterTag, null.asInstanceOf[Meter]))
  attempt("single null")(single(null))
  attempt("nested null")(nested(null))
  attempt("nested")(nested(Meter(2.0)))
  attempt("twice null")(twice(null))
  attempt("via object null")(viaObject(null))
  attempt("generic null")(generic(null))
  attempt("any null")(fromAny(null))
  attempt("any string")(fromAny("s"))
  attempt("same")(same(Meter(5.0)))
  attempt("bounded")(bounded(Meter(6.0)))
  attempt("null literal")(null.asInstanceOf[Meter])
  attempt("null value")(none)
  attempt("array null")(array(null))
  attempt("array")(array(Array(Meter(1.0))).toList)
  attempt("array element null")(array(new Array[Meter](1)).toList)
