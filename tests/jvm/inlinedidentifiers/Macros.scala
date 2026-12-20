// Back-quoted patterns in quotes and in inline methods, which dotty 3.9.0 reads from TASTy as
// variable patterns (docs/upstream-bugs.md, 102).
import scala.quoted.*

object Quoted:
  inline def quoted(x: Int): String = ${ quotedImpl('x) }
  def quotedImpl(x: Expr[Int])(using Quotes): Expr[String] =
    '{ val y = 3; Option($x) match { case Some(`y`) => "y"; case _ => "other" } }

  inline def quotedTop(x: Int): String = ${ quotedTopImpl('x) }
  def quotedTopImpl(x: Expr[Int])(using Quotes): Expr[String] =
    '{ val y = 3; $x match { case `y` => "y"; case _ => "other" } }

object Lib:
  val own = "O"
  inline def local(x: Option[String]): String =
    val wanted = "A"
    x match { case Some(`wanted`) => "is A"; case Some(n) => "is " + n; case None => "none" }
  inline def member(x: Option[String]): String =
    x match { case Some(`own`) => "own"; case _ => "other" }
  inline def top(x: String): String = { val wanted = "A"; x match { case `wanted` => "is A"; case _ => "other" } }
  inline def param(x: String, p: String): String = x match { case `p` => "p"; case _ => "other" }
