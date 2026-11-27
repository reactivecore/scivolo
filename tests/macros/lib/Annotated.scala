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
