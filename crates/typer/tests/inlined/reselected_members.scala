import scala.compiletime.summonInline

class A:
  def m: Any = "a"
class B extends A:
  override def m: Int = 1

trait Show[T]:
  def tag: Any = "show"
object Show:
  given Show[Int] with
    override def tag: Int = 7

inline def kind[T <: A](mk: () => T): String = inline mk().m match
  case _: Int => "int"
  case _ => "other"

inline def tagKind[T]: String = inline summonInline[Show[T]].tag match
  case _: Int => "int"
  case _ => "other"

object Reselected:
  def typeArgument: String = kind(() => new B)
  def summoned: String = tagKind[Int]
