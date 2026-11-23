object Fmt:
  opaque type Shown = Any
  object Shown:
    given [A: Show]: Conversion[A, Shown] = Show[A].show(_)
  sealed abstract class Show[-T]:
    def show(x: T): Shown
  object ShowAny extends Show[Any]:
    def show(x: Any): Shown = x
  object Show:
    def apply[T](using s: Show[T]): Show[T] = s
    given Show[Int] = ShowAny
    given Show[String] = ShowAny
  def str(s: Shown): String = s.toString

class Ctx(val n: Int)

case class Setting[T](default: T)
object Setting:
  extension [T](setting: Setting[T])
    def value(using c: Ctx): T = setting.default

class Settings:
  val max: Setting[Int] = Setting(32)
  val name: Setting[String] = Setting("rep")

extension (sc: StringContext) def em(args: Fmt.Shown*)(using Ctx): String =
  sc.parts.zip(args.map(Fmt.str) :+ "").map(_ + _).mkString

class Q
object Q:
  given ops: AnyRef with
    extension (q: Q) def g: Int = 1
    extension (q: Any) def g: String = "any"

@main def shownsettings(): Unit =
  given Ctx = Ctx(1)
  val settings = Settings()
  println(em"max ${settings.max.value}, name ${settings.name.value}")
  val s: String = Q().g
  val i: Int = Q().g
  println(s"$s $i")
