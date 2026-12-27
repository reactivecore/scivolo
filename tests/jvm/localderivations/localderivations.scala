import scala.compiletime.{constValue, constValueTuple, summonFrom, summonInline}
import scala.deriving.Mirror

trait Names[A] { def show(a: A): String }
object Names {
  inline def derived[A](using m: Mirror.Of[A]): Names[A] = inline m match {
    case s: Mirror.SumOf[A] => new Names[A] {
      def show(a: A): String = names(constValue[m.MirroredLabel], constValueTuple[m.MirroredElemLabels], s.ordinal(a))
    }
    case p: Mirror.ProductOf[A] => new Names[A] {
      def show(a: A): String =
        names(constValue[m.MirroredLabel], constValueTuple[m.MirroredElemLabels], p.fromProduct(a.asInstanceOf[Product]))
    }
  }
  def names(label: String, elems: Tuple, value: Any): String = s"$label${elems.toList.mkString("(", ",", ")")}#$value"
}

/** Blocks of a class body that define classes of one name, with and without a companion. */
class Blocks {
  def test(body: => Any): Unit = { body; () }

  {
    sealed trait Top derives Names
    case class A(a: Int) extends Top
    case class B(b: Int) extends Top
    test { println(summon[Names[Top]].show(B(1))) }
  }
  {
    sealed trait Great
    sealed trait Top extends Great
    case class X(x: Int) extends Top
    case class Y(y: Int) extends Top
    case class Z(z: Int) extends Top
    test { println(Names.derived[Top].show(Z(1))) }
  }
  {
    sealed trait Top
    object Top { def hello: String = "third" }
    case class P(x: Int) extends Top
    case class Q(y: Int) extends Top
    test { println(Names.derived[Top].show(Q(1)) + Top.hello) }
  }
  {
    object Top { val alone = "alone" }
    test { println(Top.alone) }
  }
  {
    case class Top(first: Int, second: String) derives Names
    test { println(summon[Names[Top]].show(Top(1, "s"))) }
  }
  {
    class Top(val n: Int)
    test { println(Top(3).n) }
  }

  val inValue = {
    sealed trait Top
    case class V(a: Int) extends Top
    Names.derived[Top].show(V(1))
  }
}

object localderivations {
  /** Each expansion copies `Top` and its companion. */
  inline def copied(n: Int): String = {
    class Top(val a: Int)
    object Top {
      given names: Names[Top] = new Names[Top] { def show(t: Top): String = s"copy ${t.a} $n" }
    }
    summonInline[Names[Top]].show(new Top(n))
  }

  inline def found[A]: String = summonFrom { case names: Names[A] => names.show(null.asInstanceOf[A]); case _ => "none" }

  def args(a: Any, b: Any = "b", c: Any = "c"): Unit = println(s"$a $b $c")

  /** Arguments out of order, which become values, and the blocks in them. */
  def moved(): Unit = {
    args(
      c = {
        class Top
        object Top { given Names[Top] = new Names[Top] { def show(t: Top): String = "found" } }
        val inner = { class Top; found[Top] }
        found[Top] + inner
      },
      a = {
        class Top
        found[Top] + { class Top; object Top { given Names[Top] = new Names[Top] { def show(t: Top): String = "inner" } }; found[Top] }
      }
    )
    args(b = { enum Top { case E, F }; Names.derived[Top].show(Top.F) }, a = { case class Top(x: Int); Names.derived[Top].show(Top(1)) })
  }

  def inMethod(): Unit = {
    {
      sealed trait Top
      case class M(a: Int) extends Top
      println(Names.derived[Top].show(M(1)))
    }
    {
      sealed trait Top derives Names
      case class N(a: Int) extends Top
      case class O(a: Int) extends Top
      println(summon[Names[Top]].show(O(1)))
      ;{
        sealed trait Top
        case class I(a: Int) extends Top
        println(Names.derived[Top].show(I(1)))
      }
    }
    moved()
    println(copied(1))
    println(copied(2))
  }

  def main(args: Array[String]): Unit = {
    println(new Blocks().inValue)
    inMethod()
  }
}
