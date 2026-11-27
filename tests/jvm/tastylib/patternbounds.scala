import scala.compiletime.{constValue, erasedValue}

class Foo
class Box[T <: Foo, U]

object Arity:
  inline def labels[L <: Tuple]: List[String] = inline erasedValue[L] match
    case _: EmptyTuple => Nil
    case _: (h *: t) => constValue[h].toString :: labels[t]

object Kinds:
  def f(x: Any): Int = x match
    case _: Box[t, u] => 1
    case _: List[a] => 2
    case _ => 0
  type F[X] = X match
    case Box[t, u] => t
    case Option[a] => a

class Outer[X]:
  class Inner[T <: X](val t: T)
  type Seq[T <: X] = List[T]

object Nested:
  val o = new Outer[String]
  def f(a: Any): Int = a match
    case i: o.Inner[t] => i.t.length
    case s: o.Seq[t] @unchecked => s.headOption.fold(0)(_.length)
    case _ => 0
