import scala.reflect.Selectable.reflectiveSelectable

opaque type Code = Int
object Code { def apply(i: Int): Code = i; extension (c: Code) def value: Int = c }

class Road { def code: Code = Code(11) }

object structuralopaque {
  def code(r: AnyRef { def code: Code }): Int = r.code.value
  def main(args: Array[String]): Unit = println(code(Road()))
}
