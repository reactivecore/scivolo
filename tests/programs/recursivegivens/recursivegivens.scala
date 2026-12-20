import scala.compiletime.*
import scala.deriving.Mirror

/** Givens of recursive types whose derivation summons them, as circe's codecs. */
object recursivegivens {
  trait Enc[A] { def name: String }
  object Enc {
    def make[A](n: String, all: => List[Enc[?]]): Enc[A] = new Enc[A] { def name = n + all.map(_.name).mkString("(", " ", ")") }
    given string: Enc[String] = make("string", Nil)
    given seq[A](using e: => Enc[A]): Enc[Seq[A]] = new Enc[Seq[A]] { def name = "seq" }

    inline def one[A]: Enc[A] = summonFrom {
      case e: Enc[A] => e
      case m: Mirror.Of[A] => derived[A]
    }
    inline def all[T <: Tuple]: List[Enc[?]] = inline erasedValue[T] match {
      case _: EmptyTuple => Nil
      case _: (h *: t) => one[h] :: all[t]
    }
    inline def derived[A](using m: Mirror.Of[A]): Enc[A] = make[A]("derived", all[m.MirroredElemTypes])
    inline def summoned[A]: Enc[Seq[A]] = make[Seq[A]]("summoned", List(summonInline[Enc[Seq[A]]]))
  }

  sealed trait Node
  case class Leaf(value: String) extends Node
  case class Branch(name: String, children: Seq[Node]) extends Node

  given Enc[Node] = Enc.derived

  trait Mark[A] { def found: String }
  def mark[A](f: => String): Mark[A] = new Mark[A] { def found = f }
  inline def seen[A]: Mark[A] = mark[A](summonFrom { case m: Mark[A] => "itself"; case _ => "nothing" })
  transparent inline def seenTyping[A]: Mark[A] = mark[A](summonFrom { case m: Mark[A] => "itself"; case _ => "nothing" })
  given Mark[Int] = seen[Int]
  given Mark[Long] = seenTyping[Long]

  def local(): String = {
    sealed trait Tree
    case class End(value: String) extends Tree
    case class Fork(children: Seq[Tree]) extends Tree
    given Enc[Tree] = Enc.derived[Tree]
    summon[Enc[Tree]].name
  }

  def main(args: Array[String]): Unit = {
    println(summon[Enc[Node]].name)
    println(summon[Mark[Int]].found)
    println(summon[Mark[Long]].found)
    println(local())
    println(Enc.summoned[Node].name)
  }
}
