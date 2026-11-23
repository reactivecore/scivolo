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
    def value(using c: Ctx): T = { println("companion"); setting.default }

extension [T](setting: Setting[T])
  def value(using c: Ctx): T = { println("in scope"); setting.default }

class Settings:
  val max: Setting[Int] = Setting(32)
  val name: Setting[String] = Setting("rep")

extension (sc: StringContext) def em(args: Fmt.Shown*)(using Ctx): String =
  sc.parts.zip(args.map(Fmt.str) :+ "").map(_ + _).mkString

class R
object RExt:
  extension (r: R) def h: Int = 1
  extension (r: Any) def h: String = "any"

@main def inscopeextensionfallback(): Unit =
  import RExt.*
  given Ctx = Ctx(1)
  val settings = Settings()
  println(em"max ${settings.max.value}, name ${settings.name.value}")
  val n: Int = settings.max.value
  val shown: Fmt.Shown = settings.name.value
  println(s"$n ${Fmt.str(shown)}")
  val s: String = R().h
  val i: Int = R().h
  println(s"$s $i")
  adaptedResults()
