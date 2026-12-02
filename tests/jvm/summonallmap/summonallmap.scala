import scala.compiletime.*
import scala.deriving.Mirror

trait Show[T]:
  def show(t: T): String
object Show:
  given [T] => Show[T] = t => t.toString
  inline def derived[T](using m: Mirror.Of[T]): Show[T] = new Show[T]:
    def show(t: T): String = inline m match
      case s: Mirror.SumOf[T] =>
        s"#${s.ordinal(t)}:" + summonAll[Tuple.Map[s.MirroredElemTypes, Show]].toList
          .asInstanceOf[List[Show[Any]]](s.ordinal(t)).show(t)
      case _ => "product"

enum Tree derives Show:
  case Leaf(v: Int)
  case Empty

@main def summonallmap(): Unit =
  println(List(Tree.Leaf(1), Tree.Empty).map(summon[Show[Tree]].show))
