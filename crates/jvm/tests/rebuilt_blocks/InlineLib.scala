import scala.quoted.*
import scala.compiletime.{summonFrom, summonInline}

trait Name { def name: String }
object Name { def apply(s: String): Name = new Name { def name = s }; given low: Name = Name("companion") }
object Givens { given imported: Name = Name("imported") }
object Mac {
  inline def named: String = summonInline[Name].name
  inline def from: String = summonFrom { case n: Name => "from " + n.name }
  transparent inline def tnamed: String = summonInline[Name].name
  inline def macroNamed: String = ${ macroNamedImpl }
  def macroNamedImpl(using Quotes): Expr[String] = '{ ${ Expr.summon[Name].get }.name + "!" }

  transparent inline def vals(inline x: Any): Any = ${ valsImpl('x) }
  def strip(using Quotes)(t: quotes.reflect.Term): quotes.reflect.Term = {
    import quotes.reflect.*
    t match { case Inlined(_, Nil, i: Inlined) => strip(i); case _ => t }
  }
  def valsImpl(x: Expr[Any])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    strip(x.asTerm) match { case Inlined(a, b, Block(ss, e)) => Inlined(a, b, Block(ss, '{ "r" + ${ e.asExpr } }.asTerm)).asExpr }
  }
  /** Adds a given around the argument. */
  transparent inline def wrap(inline x: Any): Any = ${ wrapImpl('x) }
  def wrapImpl(x: Expr[Any])(using Quotes): Expr[Any] = '{ given quoted: Name = Name("quoted"); $x }
  /** Drops the definitions of a block. */
  transparent inline def result(inline x: Any): Any = ${ resultImpl('x) }
  def resultImpl(x: Expr[Any])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    strip(x.asTerm) match { case Inlined(a, b, Block(ss, e)) => Inlined(a, b, e).asExpr }
  }
  /** Adds a given between the definitions of a block and its result. */
  transparent inline def between(inline x: Any): Any = ${ betweenImpl('x) }
  def betweenImpl(x: Expr[Any])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    x.asTerm match {
      case Inlined(a, b, Block(ss, e)) => Inlined(a, b, Block(ss, '{ given between: Name = Name("between"); ${ e.asExpr } }.asTerm)).asExpr
    }
  }
  transparent inline def id[T](inline x: T): T = x
  /** Inline methods whose bodies call the macros. */
  transparent inline def viaVals(inline x: Any): Any = Mac.vals(x)
  transparent inline def viaWrap(inline x: Any): Any = Mac.wrap(x)
  transparent inline def viaResult(inline x: Any): Any = { val pre = 1; Mac.result(x) }
  transparent inline def pair(inline x: Any): Any = (x, x)
  inline def plainVia(inline x: Any): Any = Mac.vals(x)
  transparent inline def twice(inline x: Any): Any = ${ twiceImpl('x) }
  def twiceImpl(x: Expr[Any])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    val copy = x.asTerm.changeOwner(Symbol.spliceOwner).asExpr
    '{ ($x, $copy) }
  }
  transparent inline def lambda(inline x: Any): Any = ${ lambdaImpl('x) }
  def lambdaImpl(x: Expr[Any])(using Quotes): Expr[Any] = '{ val f = () => $x; f() }
}
