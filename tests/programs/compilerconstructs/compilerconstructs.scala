import java.lang.Character.*

enum Mode(val active: Boolean = true):
  case A
  case B extends Mode(false)
  case C
  case D extends Mode(false)
object Mode:
  def from(n: Int): Option[Mode] = if n < Mode.values.length then Some(fromOrdinal(n)) else None

object Locals:
  def f(in: String): Unit =
    val colors = Array("c")
    def hp(x: Int, c: String): Unit = println(in + x + colors(0) + c)
    object T:
      def ha(xs: List[Int]): Unit =
        for x <- xs do hp(x, "t")
    T.ha(List(1, 2))

object Flags:
  object opaques:
    opaque type FlagSet = Long
    def flag(i: Int): FlagSet = 1L << i
    def bits(f: FlagSet): Long = f
  import opaques.*
  def three(i: Int): (FlagSet, FlagSet, FlagSet) = (flag(i), flag(i + 1), flag(i + 2))
  def pair(i: Int): (FlagSet, FlagSet) = (flag(i), flag(i + 4))

final class Id private (val n: Int) extends AnyVal
object Id:
  def apply(n: Int): Id = new Id(n)

def byteType(ch: Char): Boolean = getType(ch).toByte match
  case COMBINING_SPACING_MARK | ENCLOSING_MARK | NON_SPACING_MARK | MODIFIER_LETTER | DECIMAL_DIGIT_NUMBER => true
  case _ => false

def short(s: Short): String = s match
  case 100 => "hundred"
  case 1000 => "thousand"
  case _ => "other"

@main def compilerconstructs(): Unit =
  for m <- Mode.values do println(s"$m ${m.active} ${m.getClass.getName}")
  println(Mode.from(1))
  Locals.f("a")
  val (a, b, c) = Flags.three(3)
  val p = Flags.pair(1)
  println(s"${Flags.opaques.bits(a)} ${Flags.opaques.bits(b)} ${Flags.opaques.bits(c)} ${Flags.opaques.bits(p._1)}")
  println(Id(7).n)
  println(List('a', '1', '́', 'Z').map(byteType))
  println(List[Short](100, 1000, 3).map(short))
