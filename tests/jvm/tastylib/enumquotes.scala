import scala.quoted.*

object EnumQuotes:
  def localEnum(using Quotes): Expr[Int] = '{
    enum E { case A, B }
    val e: E = E.B
    val m = e match
      case E.A => 1
      case E.B => 2
    m + E.B.ordinal + E.values.length + E.valueOf("A").ordinal
  }
