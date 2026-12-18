// `hashCode` and `equals` of case classes with fields of value classes and of primitives.
final case class Bool(v: Boolean) extends AnyVal
final case class Chr(v: Char) extends AnyVal
final case class Byt(v: Byte) extends AnyVal
final case class Shrt(v: Short) extends AnyVal
final case class Integ(v: Int) extends AnyVal
final case class Lng(v: Long) extends AnyVal
final case class Flt(v: Float) extends AnyVal
final case class Dbl(v: Double) extends AnyVal
final case class Unt(v: Unit) extends AnyVal
final case class Str(v: String) extends AnyVal
final case class Gen[T](v: T) extends AnyVal
class Plain(val v: Long) extends AnyVal
class Custom(val v: Long) extends AnyVal:
  override def toString: String = "custom"
class Ordinary(val v: Long)
class OrdinaryGeneric[T](val v: T)
trait Universal extends Any
final case class Uni(v: Long) extends AnyVal with Universal

final case class Bools(a: Boolean, b: Bool)
final case class Chars(a: Char, b: Chr)
final case class Bytes(a: Byte, b: Byt)
final case class Shorts(a: Short, b: Shrt)
final case class Ints(a: Int, b: Integ)
final case class Longs(a: Long, b: Lng)
final case class Floats(a: Float, b: Flt)
final case class Doubles(a: Double, b: Dbl)
final case class Units(a: Unit, b: Unt)
final case class Strings(a: String, b: Str)
final case class Nulls(a: Null, n: Int)

final case class OnlyLong(a: Lng)
final case class OnlyDouble(a: Dbl)
final case class OnlyShort(a: Shrt)
final case class OnlyUnit(a: Unt)
final case class OnlyString(a: Str)
final case class Generic[T](a: Gen[T], n: Int)
final case class GenericDouble(a: Gen[Double])
final case class GenericLong(a: Gen[Long], b: Gen[Int])
final case class Plains(a: Plain, b: Custom, n: Int)
final case class Nested(a: GenericLong, b: Gen[Lng], c: Gen[Gen[Long]], n: Long)
final case class Universals(a: Universal, b: Uni)
final case class TypeParam[T <: Int](a: T, b: Lng)
final case class Singleton(a: 5, b: Dbl)
final case class Union(a: Int | Long, b: Lng | Null)
final case class UnionOnly(a: Int | Long, b: Lng | Dbl)
final case class Intersection[T](a: Int & T, b: Dbl)

object Opaques:
  opaque type Id = Long
  opaque type Wrapped = Lng
  opaque type Bounded <: Int = Int
  def id(v: Long): Id = v
  def wrapped(v: Long): Wrapped = Lng(v)
  def bounded(v: Int): Bounded = v
  final case class Inside(a: Id, b: Wrapped, c: Bounded)
final case class Outside(a: Opaques.Id, b: Opaques.Wrapped)
final case class OutsideBounded(a: Opaques.Bounded, b: Opaques.Wrapped)

object Aliases:
  type Millis = Lng
  type Num = Long
final case class Aliased(a: Aliases.Millis, b: Aliases.Num)

enum Event:
  case At(time: Lng, zone: Shrt)
  case Never(reason: Unt)

object valueclasshashes:
  def show(name: String, a: Any, b: Any, other: Any): Unit =
    println(s"$name ${a.hashCode} ${a.##} ${a.hashCode == b.hashCode} ${a == b} ${a == other}")

  def main(args: Array[String]): Unit =
    show("bools", Bools(true, Bool(false)), Bools(true, Bool(false)), Bools(true, Bool(true)))
    show("chars", Chars('a', Chr('b')), Chars('a', Chr('b')), Chars('a', Chr('c')))
    show("bytes", Bytes(1, Byt(-2)), Bytes(1, Byt(-2)), Bytes(1, Byt(2)))
    show("shorts", Shorts(7, Shrt(3)), Shorts(7, Shrt(3)), Shorts(7, Shrt(4)))
    show("ints", Ints(7, Integ(3)), Ints(7, Integ(3)), Ints(7, Integ(4)))
    show("longs", Longs(-1L, Lng(-1L)), Longs(-1L, Lng(-1L)), Longs(-1L, Lng(1L << 40)))
    show("longs2", Longs(1L << 40, Lng(1L << 40)), Longs(1L << 40, Lng(1L << 40)), Longs(0L, Lng(0L)))
    show("floats", Floats(2f, Flt(2f)), Floats(2f, Flt(2f)), Floats(2f, Flt(0.5f)))
    show("doubles", Doubles(2.0, Dbl(2.0)), Doubles(2.0, Dbl(2.0)), Doubles(2.0, Dbl(0.5)))
    show("nan", Doubles(0.0, Dbl(Double.NaN)), Doubles(0.0, Dbl(Double.NaN)), Doubles(0.0, Dbl(0.0)))
    show("zeros", Doubles(0.0, Dbl(0.0)), Doubles(-0.0, Dbl(-0.0)), Doubles(1.0, Dbl(0.0)))
    show("units", Units((), Unt(())), Units((), Unt(())), "units")
    show("strings", Strings("a", Str("b")), Strings("a", Str("b")), Strings("a", Str(null)))
    show("null", Strings(null, Str(null)), Strings(null, Str(null)), Strings("", Str(null)))
    show("nulls", Nulls(null, 1), Nulls(null, 1), Nulls(null, 2))

    show("onlylong", OnlyLong(Lng(-1L)), OnlyLong(Lng(-1L)), OnlyLong(Lng(5L)))
    show("onlydouble", OnlyDouble(Dbl(2.0)), OnlyDouble(Dbl(2.0)), OnlyDouble(Dbl(0.5)))
    show("onlyshort", OnlyShort(Shrt(3)), OnlyShort(Shrt(3)), OnlyShort(Shrt(4)))
    show("onlyunit", OnlyUnit(Unt(())), OnlyUnit(Unt(())), "unit")
    show("onlystring", OnlyString(Str("a")), OnlyString(Str("a")), OnlyString(Str("b")))
    show("generic", Generic(Gen("a"), 1), Generic(Gen("a"), 1), Generic(Gen('a'), 1))
    show("genericlong", GenericLong(Gen(5L), Gen(6)), GenericLong(Gen(5L), Gen(6)), GenericLong(Gen(6L), Gen(6)))
    show("plains", Plains(Plain(5), Custom(6), 7), Plains(Plain(5), Custom(6), 7), Plains(Plain(6), Custom(6), 7))
    val nested = Nested(GenericLong(Gen(5L), Gen(6)), Gen(Lng(-1L)), Gen(Gen(7L)), 8L)
    show("nested", nested, nested.copy(), nested.copy(b = Gen(Lng(1L))))
    show("universals", Universals(Uni(1L), Uni(2L)), Universals(Uni(1L), Uni(2L)), Universals(Uni(1L), Uni(3L)))
    show("typeparam", TypeParam(1, Lng(-2L)), TypeParam(1, Lng(-2L)), TypeParam(2, Lng(-2L)))
    show("singleton", Singleton(5, Dbl(1.5)), Singleton(5, Dbl(1.5)), Singleton(5, Dbl(2.5)))
    show("union", Union(1, Lng(-2L)), Union(1, Lng(-2L)), Union(1, null))
    show("uniononly", UnionOnly(1, Lng(-2L)), UnionOnly(1, Lng(-2L)), UnionOnly(1L, Dbl(-2.0)))
    show("intersection", Intersection[Any](1, Dbl(1.5)), Intersection[Any](1, Dbl(1.5)), Intersection[Any](2, Dbl(1.5)))

    val inside = Opaques.Inside(Opaques.id(-1L), Opaques.wrapped(-2L), Opaques.bounded(3))
    show("inside", inside, inside.copy(), inside.copy(b = Opaques.wrapped(2L)))
    val outside = Outside(Opaques.id(-1L), Opaques.wrapped(-2L))
    show("outside", outside, outside.copy(), outside.copy(a = Opaques.id(1L)))
    val bounded = OutsideBounded(Opaques.bounded(-1), Opaques.wrapped(-2L))
    show("outsidebounded", bounded, bounded.copy(), bounded.copy(a = Opaques.bounded(1)))
    show("aliased", Aliased(Lng(-1L), -1L), Aliased(Lng(-1L), -1L), Aliased(Lng(-1L), 1L))

    show("enum", Event.At(Lng(-1L), Shrt(4)), Event.At(Lng(-1L), Shrt(4)), Event.At(Lng(-1L), Shrt(5)))
    show("enumunit", Event.Never(Unt(())), Event.Never(Unt(())), Event.At(Lng(0L), Shrt(0)))
    show("value", Lng(-1L), Lng(-1L), Lng(1L))
    show("valuegeneric", Gen(Lng(-1L)), Gen(Lng(-1L)), Gen(-1L))
    show("valuenull", Str(null), Str(null), Str(""))
    show("valueunit", Unt(()), Unt(()), ())
    show("plain", Plain(-1L), Plain(-1L), Plain(1L))
    show("genericnan", GenericDouble(Gen(nan)), GenericDouble(Gen(nan)), GenericDouble(Gen(0.0)))
    println(GenericDouble(Gen(0.0)) == GenericDouble(Gen(-0.0)))
    genericValues()

  def nan: Double = Double.NaN
  def genNan: Gen[Double] = Gen(nan)

  def genericValues(): Unit =
    val a = genNan
    val b = genNan
    println(s"calls ${genNan == genNan} values ${a == b} ${a == a} mixed ${a == genNan} ${genNan == b}")
    println(s"units ${Gen(()) == Gen(())}")
    println(s"any ${Gen[Any](1) == Gen[Any](1L)} ${Gen[Any](nan) == Gen[Any](nan)}")
    println(s"new ${new Plain(1L) == new Plain(1L)} ${new Plain(1L) == new Plain(2L)}")
    println(s"ordinary ${new Ordinary(1L) == new Ordinary(1L)} ${new Ordinary(1L) != new Ordinary(1L)}")
    println(s"ordinary generic ${new OrdinaryGeneric("a") == new OrdinaryGeneric("a")}")
