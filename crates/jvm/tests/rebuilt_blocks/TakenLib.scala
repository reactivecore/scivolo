import scala.quoted.*

object M {
  inline def opVal(v: Int): Int = ${ oI('v) }
  inline def opInl(inline v: Int): Int = ${ oI('v) }
  inline def opName(v: => Int): Int = ${ oI('v) }
  def oI(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    '{ lazy val f = $v; f + f }.asTerm.underlyingArgument.asExprOf[Int]
  }
  inline def gVal(v: Int): Int = ${ gI('v) }
  def gI(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    '{ given f: Int = $v; f + summon[Int] }.asTerm.underlyingArgument.asExprOf[Int]
  }
  inline def oVal(v: Int): Int = ${ obI('v) }
  def obI(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    '{ object O { val x = $v }; O.x + O.x }.asTerm.underlyingArgument.asExprOf[Int]
  }
  inline def cVal(v: Int): Int = ${ cI('v) }
  def cI(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    '{ class C { lazy val x = $v }; val c = new C; c.x + c.x }.asTerm.underlyingArgument.asExprOf[Int]
  }
  inline def two(v: Int): Int = ${ twoI('v) }
  def twoI(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    val a = '{ lazy val f = $v; f + f }.asTerm.underlyingArgument.asExprOf[Int]
    '{ lazy val f = $a; f + $a }.asTerm.underlyingArgument.asExprOf[Int]
  }
  inline def plain(v: Int): Int = ${ plainI('v) }
  def plainI(v: Expr[Int])(using Quotes): Expr[Int] = '{ lazy val f = $v; f + f }
  inline def inInlined(v: Int): Int = ${ inlI('v) }
  def inlI(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    '{ lazy val f = $v; f + f }.asTerm match {
      case Inlined(c, b, Block(ss, e)) => Inlined(c, b, Block(ss, '{ ${ e.asExprOf[Int] } + 1 }.asTerm)).asExprOf[Int]
    }
  }
  inline def made(v: Int): Int = ${ madeI('v) }
  def madeI(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    ValDef.let(Symbol.spliceOwner, "q", '{ lazy val f = $v; f + f }.asTerm.underlyingArgument)(r => '{ ${ r.asExprOf[Int] } * 2 }.asTerm).asExprOf[Int]
  }
  inline def rec(v: Int): Int = ${ recI('v) }
  def recI(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    '{ lazy val a: Int = $v + (if (b > 100) 1 else 0); lazy val b: Int = 7; def g(i: Int): Int = if (i == 0) a else g(i - 1); g(3) + b }.asTerm.underlyingArgument.asExprOf[Int]
  }
}
