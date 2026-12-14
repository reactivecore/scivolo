import scala.compiletime.*

trait Pickler[T]:
  def name: String
given Pickler[Int] = new Pickler[Int] { def name = "int" }
given Pickler[String] = new Pickler[String] { def name = "string" }

inline def picklers[Fields <: Tuple]: Tuple.Map[Fields, Pickler] =
  inline erasedValue[Fields] match
    case _: (fieldType *: fieldTypesTail) =>
      val head = summonInline[Pickler[fieldType]]
      val tail = picklers[fieldTypesTail]
      Tuple.fromArray((head +: tail.toArray)).asInstanceOf[Tuple.Map[Fields, Pickler]]
    case _: EmptyTuple.type => EmptyTuple.asInstanceOf[Tuple.Map[Fields, Pickler]]

type Elem[X] = X match
  case String => Char
  case List[t] => t

def reordered[X](x: X): Elem[X] = x match
  case l: List[t] => l.head.asInstanceOf[Elem[X]]
  case s: String => s.charAt(0).asInstanceOf[Elem[X]]

def ordered[X](x: X): Elem[X] = x match
  case s: String => s.charAt(0)
  case l: List[t] => l.head

object reorderedcases:
  def main(args: Array[String]): Unit =
    val ps = picklers[(Int, String)]
    println(ps.toList.map(_.asInstanceOf[Pickler[?]].name))
    println((reordered("ab"), reordered(List(1)), ordered("cd"), ordered(List(2))))
