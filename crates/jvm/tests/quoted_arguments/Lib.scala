import scala.quoted.*
object Mac {
  inline def of(inline x: Any): String = ${ ofImpl('x) }
  inline def val_(x: Any): String = ${ ofImpl('x) }
  inline def name_(x: => Any): String = ${ ofImpl('x) }
  transparent inline def tr(inline x: Any): String = ${ ofImpl('x) }
  inline def all(inline xs: Any*): String = ${ allImpl('xs) }
  inline def twice(inline a: Any)(inline b: Any): String = ${ twiceImpl('a, 'b) }
  inline def under(inline x: Any): String = ${ underImpl('x) }
  inline def here(): String = ${ hereImpl }
  inline def line(inline x: Any): String = ${ lineImpl('x) }

  def show(using Quotes)(t: quotes.reflect.Term): String = {
    val p = t.pos
    s"${p.sourceFile.name}:${p.start}-${p.end}"
  }
  def ofImpl(x: Expr[Any])(using Quotes): Expr[String] = Expr(show(quotes.reflect.asTerm(x)))
  def allImpl(xs: Expr[Seq[Any]])(using Quotes): Expr[String] = Expr(show(quotes.reflect.asTerm(xs)))
  def twiceImpl(a: Expr[Any], b: Expr[Any])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    Expr(show(a.asTerm) + " " + show(b.asTerm))
  }
  def underImpl(x: Expr[Any])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    Expr(show(x.asTerm.underlying) + " " + show(x.asTerm.underlyingArgument))
  }
  def hereImpl(using Quotes): Expr[String] = {
    val p = quotes.reflect.Position.ofMacroExpansion
    Expr(s"${p.sourceFile.name}:${p.start}-${p.end}")
  }
  def lineImpl(x: Expr[Any])(using Quotes): Expr[String] = {
    val p = quotes.reflect.asTerm(x).pos
    Expr(s"${p.startLine} ${p.startColumn} ${p.sourceCode}")
  }

  inline def quoted(inline x: Int): String = ${ impl('x) }
  def impl(x: Expr[Int])(using Quotes): Expr[String] = '{ Mac.of("abc".length) }
  inline def splice(inline x: Int): String = ${ spliceImpl('x) }
  def spliceImpl(x: Expr[Int])(using Quotes): Expr[String] = '{ Mac.of($x) }
  inline def mixed(inline x: Int): String = ${ mixedImpl('x) }
  def mixedImpl(x: Expr[Int])(using Quotes): Expr[String] = '{ Mac.of($x + 1) }
  inline def qval(): String = ${ qvalImpl }
  def qvalImpl(using Quotes): Expr[String] = '{ Mac.val_("abc".length) }
  inline def qname(): String = ${ qnameImpl }
  def qnameImpl(using Quotes): Expr[String] = '{ Mac.name_("abc".length) }
  transparent inline def qtr(): String = ${ qtrImpl }
  def qtrImpl(using Quotes): Expr[String] = '{ Mac.tr("abc".length) }
  inline def qconst(): String = ${ qconstImpl }
  def qconstImpl(using Quotes): Expr[String] = '{ Mac.of(12) }
  inline def qall(): String = ${ qallImpl }
  def qallImpl(using Quotes): Expr[String] = '{ Mac.all(1, "b".length) }
  inline def qtwice(inline x: Int): String = ${ qtwiceImpl('x) }
  def qtwiceImpl(x: Expr[Int])(using Quotes): Expr[String] = '{ Mac.twice("a".length)($x) }
  inline def qunder(): String = ${ qunderImpl }
  def qunderImpl(using Quotes): Expr[String] = '{ Mac.under("abc".length) }
  inline def qhere(): String = ${ qhereImpl }
  def qhereImpl(using Quotes): Expr[String] = '{ Mac.here() }
  inline def qdeep(): String = ${ qdeepImpl }
  def qdeepImpl(using Quotes): Expr[String] = '{ Mac.quoted("ab".length) }
  inline def qlocal(): String = ${ qlocalImpl }
  def qlocalImpl(using Quotes): Expr[String] = '{ val s = "abc"; Mac.of(s.length) }
  inline def qlambda(): String = ${ qlambdaImpl }
  def qlambdaImpl(using Quotes): Expr[String] = '{ List(1).map(i => Mac.of(i + 1)).head }
  inline def body(inline x: Int): String = Mac.of(x + 1)
  inline def bodyConst(): String = Mac.of("abc".length)
  inline def qbody(): String = ${ qbodyImpl }
  def qbodyImpl(using Quotes): Expr[String] = '{ Mac.bodyConst() }
  inline def lines(): String = ${ linesImpl }
  def linesImpl(using Quotes): Expr[String] = '{ Mac.line("abc".length) }
  inline def qblock(): String = ${ qblockImpl }
  def qblockImpl(using Quotes): Expr[String] = '{ Mac.of { val z = 1; z + 1 } }
}
