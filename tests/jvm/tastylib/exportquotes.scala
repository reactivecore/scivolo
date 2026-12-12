import scala.quoted.*

class Box(val content: String) {
  def get: String = content
  def twice(n: Int): String = content * n
}

object ExportQuotes {
  inline def f: String = ${ impl }
  def impl(using Quotes): Expr[String] = '{
    object E {
      private val b = Box("x")
      export b.{get, twice}
    }
    E.get + E.twice(2)
  }
}
