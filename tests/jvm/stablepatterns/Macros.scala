// Macros and inline methods that match stable identifiers with names of variables.
import scala.quoted.*

object Names:
  val lower = "L"
  val Upper = "U"
  object inner { val deep = "D" }

enum Color { case Red, Green }
case class Box(s: String)
object Both { def unapplySeq(s: String): Option[Seq[String]] = Some(s.split(",").toSeq) }

object Mac:
  val own = "O"
  inline def check: List[String] = ${ impl }

  def one(s: String, p: String): String =
    import Names.*
    val wanted = "A"
    val opt = Option(s)
    List(
      opt match { case Some(`wanted`) => "wanted"; case _ => "-" },
      opt match { case Some(`lower`) => "lower"; case _ => "-" },
      opt match { case Some(Upper) => "Upper"; case _ => "-" },
      opt match { case Some(Names.lower) => "Names.lower"; case _ => "-" },
      opt match { case Some(inner.deep) => "deep"; case _ => "-" },
      opt match { case Some(`own`) => "own"; case _ => "-" },
      opt match { case Some(this.own) => "this.own"; case _ => "-" },
      opt match { case Some(`p`) => "param"; case _ => "-" },
      s match { case `wanted` => "top"; case _ => "-" },
      s match { case x @ `wanted` => "bind " + x; case _ => "-" },
      opt match { case Some(x @ `wanted`) => "nbind " + x; case _ => "-" },
      opt match { case Some(`wanted` | `lower`) => "alt"; case _ => "-" },
      opt match { case Some(x @ (`wanted` | "L")) => "balt " + x; case _ => "-" },
      opt match { case Some(`wanted`: String) => "typed"; case _ => "-" },
      opt match { case Some(Upper: String) => "typedU"; case _ => "-" },
      Box(s) match { case Box(`wanted`) => "case class"; case _ => "-" },
      List(s, s) match { case List(`wanted`, _) => "seq"; case _ => "-" },
      List(s, s) match { case List(_, `wanted`*) => "seqs"; case _ => "-" },
      List(s, s) match { case `wanted` :: _ => "cons"; case _ => "-" },
      (s + ",z") match { case Both(`wanted`, rest*) => "unapplySeq " + rest; case _ => "-" },
      (1, (s, 2)) match { case (_, (`wanted`, _)) => "nested"; case _ => "-" },
      (try throw new Exception(s) catch { case e: Exception => e.getMessage match { case `wanted` => "try"; case _ => "-" } }),
      List(opt).collect { case Some(`wanted`) => "pf" }.mkString,
      (for case Some(`wanted`) <- List(opt) yield "for").mkString,
      opt match { case Some(x) if x == wanted => "guard"; case _ => "-" },
      (s, p) match { case (`p`, `s`) => "swap"; case _ => "-" },
    ).filter(x => x != "-" && x != "").mkString(s + ": ", " ", "")

  def impl(using Quotes): Expr[List[String]] =
    val red = Color.Red
    val colors = Color.values.toList.map { case `red` => "r"; case Color.Green => "g"; case _ => "?" }
    val given_ = Option("g") match { case Some(given String) => summon[String]; case _ => "-" }
    Expr(List("A", "B", "L", "U", "D", "O").map(one(_, "B")) ++ colors :+ given_)

  inline def inl(x: Option[String]): String =
    val wanted = "A"
    x match { case Some(`wanted`) => "is A"; case Some(n) => "is " + n; case None => "none" }

  inline def inl2(x: Option[String]): String =
    x match { case Some(`own`) => "own"; case Some(Names.lower) => "lower"; case Some(n) => "is " + n; case None => "none" }

  inline def inlp(x: String, p: String): String =
    x match { case `p` => "p"; case _ => "no" }

  inline def pass(inline x: String): String = ${ passImpl('x) }
  def passImpl(x: Expr[String])(using Quotes): Expr[String] = '{ $x + "!" }
