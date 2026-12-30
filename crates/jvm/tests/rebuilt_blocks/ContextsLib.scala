import scala.quoted.*
import scala.compiletime.summonInline

trait Name { def name: String }
object Name { def apply(s: String): Name = new Name { def name = s }; given low: Name = Name("companion") }
trait Other { def name: String }
object Other { def apply(s: String): Other = new Other { def name = s }; given low: Other = Other("other companion") }
object Mac {
  inline def named: String = summonInline[Name].name
  inline def other: String = summonInline[Other].name
  inline def macroNamed: String = ${ macroNamedImpl }
  def macroNamedImpl(using Quotes): Expr[String] = '{ ${ Expr.summon[Name].get }.name + "!" }
  transparent inline def same(inline x: Any): Any = ${ sameImpl('x) }
  def sameImpl(x: Expr[Any])(using Quotes): Expr[Any] = x
  /** The result of a block without its definitions. */
  transparent inline def result(inline x: Any): Any = ${ resultImpl('x) }
  def resultImpl(x: Expr[Any])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    def go(t: Term): Term = t match { case Inlined(_, _, e) => go(e); case Block(_, e) => e; case t => t }
    go(x.asTerm).asExpr
  }

  /** Context function arguments, applied to a given of the body or a value. */
  transparent inline def in(inline f: Name ?=> Any): Any = { given body: Name = Name("body"); f }
  transparent inline def inMacro(inline f: Name ?=> Any): Any = { given body: Name = Name("body"); same(f) }
  transparent inline def explicit(inline f: Name ?=> Any): Any = f(using Name("arg"))
  transparent inline def kept(inline f: Name ?=> Any): Any = { given body: Name = Name("body"); val g: Name ?=> Any = f; g(using Name("z")) }
  transparent inline def twice(inline f: Name ?=> Any): Any = { val a = { given b1: Name = Name("b1"); f }; val b = { given b2: Name = Name("b2"); f }; (a, b) }
  transparent inline def two(inline f: (Name, Other) ?=> Any): Any = { given b1: Name = Name("body"); given b2: Other = Other("other body"); f }
  transparent inline def bodyResult(inline x: Any): Any = { given body: Name = Name("body"); result(x) }

  /** Arguments evaluated before the body. */
  transparent inline def value(x: Any): Any = same((x, named))
  transparent inline def valueBody(x: Any): Any = { given body: Name = Name("body"); same((x, named)) }
  transparent inline def valueOnly(x: Any): Any = (x, x)
  transparent inline def byName(x: => Any): Any = { given body: Name = Name("body"); (x, x) }
}
