package sflib

import scala.compiletime.summonFrom

trait Show[T]:
  def show(t: T): String

object Show:
  given Show[Int] with
    def show(t: Int): String = s"Int($t)"

object Shown:
  inline def apply[T](t: T): String = summonFrom {
    case given Show[T] => summon[Show[T]].show(t)
    case _ => String.valueOf(t)
  }
