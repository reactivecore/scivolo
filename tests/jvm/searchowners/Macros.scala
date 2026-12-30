// A macro given names the definitions around the implicit search that finds it.
package searchowners

import scala.quoted.*

trait Trace { def path: String }
object Trace {
  inline given auto: Trace = ${ impl }

  def impl(using Quotes): Expr[Trace] = {
    import quotes.reflect.*
    def names(s: Symbol): List[String] =
      if (s == Symbol.noSymbol || s.isClassDef || s.isPackageDef) Nil else s.name :: names(s.owner)
    val at = names(Symbol.spliceOwner).filter(_ != "macro").reverse.mkString(".")
    '{ new Trace { def path = ${ Expr(at) } } }
  }
}
