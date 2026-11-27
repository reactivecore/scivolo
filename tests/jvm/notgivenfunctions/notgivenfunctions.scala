import scala.language.implicitConversions
import scala.util.NotGiven

trait Modifier { def render: String }
trait Frag extends Modifier

case class Text(s: String) extends Frag { def render: String = s }
case class Attr(s: String) extends Modifier { def render: String = s"[$s]" }
case class Style(s: String) extends Modifier { def render: String = s"{$s}" }
case class Id(s: String)

implicit def SeqNode[A](xs: Seq[A])(using ev: A => Modifier, nf: NotGiven[A => Frag]): Modifier =
  new Modifier { def render: String = xs.map(x => ev(x).render).mkString }

implicit def SeqFrag[A](xs: Seq[A])(using ev: A => Frag): Frag =
  new Frag { def render: String = xs.map(x => ev(x).render).mkString("(", "", ")") }

def div(ms: Modifier*): String = ms.map(_.render).mkString("<div>", "", "</div>")

def given_?[T](using n: NotGiven[T] = null): Boolean = n == null

object Conversions {
  implicit def styleFrag(s: Style): Frag = Text(s.s)
  given Conversion[Id, Frag] = i => Text("#" + i.s)
  given (Id => String) = _.s
  given (() => Int) = () => 1
}

object notgivenfunctions {
  def main(args: Array[String]): Unit = {
    println(div(Seq(Attr("a"), Attr("b"))))
    println(div(Seq(Text("a"), Text("b"))))
    println(List(given_?[Attr => Frag], given_?[Text => Frag], given_?[Text => Modifier]))
    println(List(given_?[Int => Long], given_?[Long => Int], given_?[String => Int]))
    println(List(given_?[Style => Frag], given_?[Id => Frag], given_?[Id => String], given_?[() => Int]))
    import Conversions.{given, *}
    println(div(Seq(Style("s"))))
    println(List(given_?[Style => Frag], given_?[Id => Frag], given_?[Id => String], given_?[() => Int]))
    println(List(given_?[Style => Modifier], given_?[Attr => Frag]))
  }
}
