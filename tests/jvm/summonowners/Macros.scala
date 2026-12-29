// A macro given names the definitions of a quote around the splice whose search finds it.
package summonowners

import scala.quoted.*

class Trace(val path: String)
object Trace {
  inline given auto: Trace = ${ impl }

  def impl(using Quotes): Expr[Trace] = {
    import quotes.reflect.*
    def names(s: Symbol): List[String] =
      if (s == Symbol.noSymbol || s.isPackageDef) Nil else s.name :: names(s.owner)
    val at = names(Symbol.spliceOwner).filter(_ != "macro").reverse.mkString(".")
    '{ new Trace(${ Expr(at) }) }
  }
}

class Traced(val path: String)
object Traced {
  inline given traced: (t: Trace) => Traced = {
    val inTraced = t.path
    class Local { def path = inTraced }
    val make = (_: Int) => new Local().path
    new Traced(make(1))
  }
}

class Quoted[T](val path: String)
object Quoted {
  inline given quoted: [T] => Quoted[T] = ${ impl[T] }

  def impl[T: Type](using Quotes): Expr[Quoted[T]] =
    '{ val inQuoted = ${ Expr.summon[Trace].get }; new Quoted[T](inQuoted.path) }
}

object Macros {
  private def trace(using Quotes): Expr[Trace] = Expr.summon[Trace].get
  private def traced(using Quotes): Expr[Traced] = Expr.summon[Traced].get

  inline def inVals: String = ${ inValsImpl }
  def inValsImpl(using Quotes): Expr[String] =
    '{ val a = $trace; val b = ${ '{ val c = $trace; c } }; a.path + " " + b.path }

  inline def inDefs: String = ${ inDefsImpl }
  def inDefsImpl(using Quotes): Expr[String] =
    '{ def f = { val same = $trace; same.path }; def g = { val same = $trace; same.path }; f + " " + g }

  inline def inLambda: String = ${ inLambdaImpl }
  def inLambdaImpl(using Quotes): Expr[String] = '{ List(1).map(_ => $trace.path).head }

  inline def inClass: String = ${ inClassImpl }
  def inClassImpl(using Quotes): Expr[String] =
    '{ class K { val m = $trace; def n = $traced.path }; new K().m.path + " " + new K().n }

  inline def beforeQuote: String = ${ beforeQuoteImpl }
  def beforeQuoteImpl(using Quotes): Expr[String] = {
    val before = trace
    '{ val after = $before; after.path }
  }

  inline def direct: Traced = ${ directImpl }
  def directImpl(using Quotes): Expr[Traced] = traced

  inline def throughQuoted: String = ${ throughQuotedImpl }
  def throughQuotedImpl(using Quotes): Expr[String] =
    '{ val x = ${ Expr.summon[Quoted[Int]].get }; val y = ${ Expr.summon[Quoted[Int]].get }; x.path + " " + y.path }

  inline def inMade: String = ${ inMadeImpl }
  def inMadeImpl(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val made =
      Symbol.newMethod(Symbol.spliceOwner, "made", MethodType(Nil)(_ => Nil, _ => TypeRepr.of[String]))
    val definition = DefDef(made, _ => {
      given Quotes = made.asQuotes
      Some('{ $trace.path }.asTerm.changeOwner(made))
    })
    Block(List(definition), Apply(Ref(made), Nil)).asExprOf[String]
  }
}
