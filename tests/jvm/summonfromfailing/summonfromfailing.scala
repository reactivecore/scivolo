import scala.compiletime.*

class Show[T](val s: String)
object Show {
  transparent inline given derived[T]: Show[T] = inline erasedValue[T] match {
    case _: Option[t] => Show[T]("opt " + summonInline[Show[t]].s)
  }
}

inline def sg[T]: String = summonFrom { case s: Show[T] => s.s; case _ => "none" }
object Test {
  def main(args: Array[String]): Unit = println(sg[String])
}
