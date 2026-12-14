// enumeratum: findValues of an enum, and of value enums, whose macro asks dotty's compiler
// context for -Yretain-trees (the quirk `enumeratum`).
import _root_.enumeratum.*
import _root_.enumeratum.values.*

sealed trait Color extends EnumEntry
object Color extends Enum[Color]:
  case object Red extends Color
  case object Green extends Color
  val values = findValues

sealed abstract class Level(val value: Int) extends IntEnumEntry
object Level extends IntEnum[Level]:
  case object Low extends Level(1)
  case object High extends Level(2)
  val values = findValues

sealed abstract class Unit_(val value: String, val long: String) extends StringEnumEntry
object Unit_ extends StringEnum[Unit_]:
  case object Metre extends Unit_("m", "metre")
  case object Second extends Unit_(long = "second", value = "s")
  val values = findValues

@main def EnumeratumMain(): Unit =
  println(Color.values)
  println(Color.withName("Green"))
  println(Level.values)
  println(Level.withValue(2))
  println(Unit_.values)
  println(Unit_.withValueOpt("s").map(_.long))
