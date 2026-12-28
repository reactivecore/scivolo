import scala.quoted.*
import scala.compiletime.summonInline

trait Name { def name: String }
object Mac {
  inline def named: String = summonInline[Name].name
  transparent inline def reb[T](inline x: T): T = ${ rebImpl[T]('x) }
  def rebImpl[T: Type](x: Expr[T])(using Quotes): Expr[T] = {
    import quotes.reflect.*
    def go(t: Term): Term = t match {
      case Inlined(a, b, e) => Inlined(a, b, go(e))
      case Block(ss, e) => Block(ss, e)
      case t => t
    }
    go(x.asTerm).asExprOf[T]
  }
  inline def plus(inline x: Int): Int = ${ plusImpl('x) }
  def plusImpl(x: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    x.asTerm.underlyingArgument match {
      case Block(ss, e) => Block(ss, '{ ${ e.asExprOf[Int] } + 100 }.asTerm).asExprOf[Int]
      case t => t.asExprOf[Int]
    }
  }
  inline def lz(inline v: Int): Int = ${ lzImpl('v) }
  def lzImpl(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    '{ lazy val f = $v; f + f }.asTerm.underlyingArgument.asExprOf[Int]
  }
  inline def lzPlain(inline v: Int): Int = ${ lzPlainImpl('v) }
  def lzPlainImpl(v: Expr[Int])(using Quotes): Expr[Int] = '{ lazy val f = $v; f + f }
  inline def gv(inline v: Int): Int = ${ gvImpl('v) }
  def gvImpl(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    '{ given Int = $v; summon[Int] + summon[Int] }.asTerm.underlyingArgument.asExprOf[Int]
  }
  inline def df(inline v: Int): Int = ${ dfImpl('v) }
  def dfImpl(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    '{ def f = $v; f + f }.asTerm.underlyingArgument.asExprOf[Int]
  }
  inline def nested(inline v: Int): Int = ${ nestedImpl('v) }
  def nestedImpl(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    '{ lazy val f = { lazy val g = $v; g + g }; object O { lazy val h = f }; f + O.h }.asTerm.underlyingArgument.asExprOf[Int]
  }
  inline def lam(inline v: Int): Int = ${ lamImpl('v) }
  def lamImpl(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    '{ val g = (i: Int) => { lazy val f = $v + i; f + f }; g(1) }.asTerm.underlyingArgument.asExprOf[Int]
  }
  inline def owner(inline v: Int): Int = ${ ownerImpl('v) }
  def ownerImpl(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    val s = Symbol.newVal(Symbol.spliceOwner, "x", TypeRepr.of[Int], Flags.Lazy, Symbol.noSymbol)
    val d = ValDef(s, Some(v.asTerm.changeOwner(s)))
    Block(List(d), '{ ${ Ref(s).asExprOf[Int] } + ${ Ref(s).asExprOf[Int] } }.asTerm).asExprOf[Int]
  }
  inline def twice(inline v: Int): Int = ${ twiceImpl('v) }
  def twiceImpl(v: Expr[Int])(using Quotes): Expr[Int] = '{ $v + $v }
  inline def mapped(inline v: Int): Int = ${ mappedImpl('v) }
  def mappedImpl(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    val m = new TreeMap {}
    m.transformTerm(v.asTerm)(Symbol.spliceOwner).asExprOf[Int]
  }
}
