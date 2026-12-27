import scala.quoted.*

object M:
  opaque type O = Int
  def mk(i: Int): O = { print(s"[$i]"); i }
  def value(o: O): Int = o

  inline def sum(xs: O*): Int = xs.sum
  inline def sumInline(inline xs: O*): Int = xs.sum + xs.size
  inline def choose(inline first: Boolean, inline a: O, inline b: O): Int = inline if first then a else b

  def matchedI(xs: Expr[Any])(using Quotes): Expr[String] = xs match
    case '{ $s: Seq[Int] } => Expr("Seq[Int]")
    case _ => Expr("opaque")
  inline def matched(inline xs: O*): String = ${ matchedI('xs) }
