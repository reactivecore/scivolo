package macrolib

@scala.annotation.experimental
object Annotated:
  def run(): Int =
    @traced("inner") def inner(x: Int): Int = x + 1
    inner(1)

@scala.annotation.experimental
object QuotedAnnotated:
  import scala.quoted.*
  def quoted(using Quotes): Expr[Int] = '{
    @labelled def inner(x: Int): Int = x + 1
    inner(1)
  }

@scala.annotation.experimental
object PatternAnnotated:
  import scala.quoted.*
  def matches(e: Expr[Int])(using Quotes): Boolean = e match
    case '{ @macrolib.labelled def inner(x: Int): Int = x + 1; inner(1) } => true
    case _ => false
