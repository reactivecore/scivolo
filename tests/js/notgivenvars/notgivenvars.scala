import scala.language.implicitConversions
import scala.util.NotGiven

trait Modifier { def show: String }
trait Frag extends Modifier
class Tag(name: String) extends Frag { def show = name }

object all {
  implicit def SeqFrag[A](xs: Seq[A])(implicit ev: A => Frag): Frag =
    new Frag { def show = xs.map(ev(_).show).mkString("[", ",", "]") }
  implicit def OptionFrag[A](xs: Option[A])(implicit ev: A => Frag): Frag =
    new Frag { def show = xs.map(ev(_).show).mkString("?(", "", ")") }
  implicit def SeqNode[A](xs: Seq[A])(using ev: A => Modifier, nf: NotGiven[A => Frag]): Modifier =
    new Modifier { def show = xs.map(ev(_).show).mkString("N[", ",", "]") }
  implicit def OptionNode[A](xs: Option[A])(using ev: A => Modifier, nf: NotGiven[A => Frag]): Modifier =
    new Modifier { def show = xs.map(ev(_).show).mkString("N?(", "", ")") }
  def div(ms: Modifier*): Tag = Tag(ms.map(_.show).mkString("div(", ",", ")"))
}

object NotGivenVars {
  import all.*
  def main(args: Array[String]): Unit = {
    val description: Option[String] = Some("d")
    println(div(description.map(it => Seq(Tag(it), Tag("br")))).show)
  }
}
