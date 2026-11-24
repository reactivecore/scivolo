class State(val n: Int)
class Ctx(val state: State)

case class Setting[T](default: T):
  def valueIn(s: State): T = if s.n > 0 then default else default

object Setting:
  extension [T](setting: Setting[T])
    def value(using c: Ctx): T = setting.valueIn(c.state)
    def label(using s: State): String = s"companion ${s.n}"

trait Command:
  extension [T](setting: Setting[T])
    protected def value(using s: State): T = setting.valueIn(s)
    protected def label(using s: State): String = s"in-scope ${s.n}"

  def explicitly(s: Setting[Int]): String = s.label(using State(3))

  def width(s: Setting[Int])(using Ctx): Int = s.value

  def height(s: Setting[Int])(using State): Int = s.value + 1

object extensionusingfallback extends Command:
  def main(args: Array[String]): Unit =
    given Ctx = Ctx(State(1))
    println(width(Setting(80)))
    println(height(Setting(24))(using State(2)))
    println(explicitly(Setting(0)))
