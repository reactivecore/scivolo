import scala.language.implicitConversions
import scala.util.NotGiven

trait Modifier { def show: String }
trait Frag extends Modifier
class Text(s: String) extends Frag { def show = s }
class Attr(s: String) extends Modifier { def show = s"@$s" }

object conversions {
  implicit def SeqFrag[A](xs: Seq[A])(using ev: A => Frag): Frag =
    new Frag { def show = xs.map(ev(_).show).mkString("F[", ",", "]") }
  implicit def OptionFrag[A](xs: Option[A])(using ev: A => Frag): Frag =
    new Frag { def show = xs.map(ev(_).show).mkString("F?(", "", ")") }
  implicit def SeqNode[A](xs: Seq[A])(using ev: A => Modifier, nf: NotGiven[A => Frag]): Modifier =
    new Modifier { def show = xs.map(ev(_).show).mkString("N[", ",", "]") }
  implicit def OptionNode[A](xs: Option[A])(using ev: A => Modifier, nf: NotGiven[A => Frag]): Modifier =
    new Modifier { def show = xs.map(ev(_).show).mkString("N?(", "", ")") }
  def div(ms: Modifier*): String = ms.map(_.show).mkString("<div>", "", "</div>")
}

object NotGivenOpenVars {
  import conversions.*
  def main(args: Array[String]): Unit = {
    println(div(Option.when(true)(Seq(Attr("a"), Attr("b")))))
    println(div(Option.when(true)(Seq(Text("t")))))
  }
}
