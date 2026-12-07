import scala.quoted.*

object InlinedQuote:
  inline def body(using Quotes): Expr[String] = '{
    enum E { case A, B }
    E.values.mkString(",")
  }
  def user(using Quotes): Expr[String] = body
