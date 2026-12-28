import scala.quoted.*

object Mac {
  transparent inline def call(inline q: Any, inline name: String)(inline args: Any*): Any = ${ impl('q, 'name, 'args) }
  transparent inline def callT[T](inline q: Any, inline name: String)(inline args: Any*): Any = ${ implT[T]('q, 'name, 'args) }
  transparent inline def callR[R](inline q: Any, inline name: String)(inline args: Any*): Any = ${ implR[R]('q, 'name, 'args) }
  transparent inline def curried(inline q: Any, inline name: String, inline more: Int)(inline args: Any*): Any = ${ implC('q, 'name, 'more, 'args) }
  transparent inline def spread(inline q: Any, inline name: String, inline a: Int)(inline args: Int*): Any = ${ spreadImpl('q, 'name, 'a, 'args) }
  def spreadImpl(q: Expr[Any], name: Expr[String], a: Expr[Int], args: Expr[Seq[Int]])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    val one = a.asTerm.underlyingArgument
    val more = args.asTerm.underlyingArgument
    val ts = if name.valueOrAbort.endsWith("xs") then List(one, NamedArg("xs", more)) else List(one, more)
    Select.overloaded(q.asTerm.underlyingArgument, method(name.valueOrAbort), Nil, ts).asExpr
  }
  inline def show(inline q: Any, inline name: String)(inline args: Any*): String = ${ showImpl('q, 'name, 'args) }
  transparent inline def make[C](inline args: Any*): Any = ${ makeImpl[C]('args) }
  transparent inline def makeT[C, T](inline args: Any*): Any = ${ makeTImpl[C, T]('args) }

  private def terms(using Quotes)(args: Expr[Seq[Any]], name: String): List[quotes.reflect.Term] = {
    import quotes.reflect.*
    val names = name.split(" ").toList.drop(1).map(Option(_).filter(_ != "_")).padTo(100, None)
    val ts = args match
      case Varargs(es) => es.toList.map(_.asTerm.underlyingArgument)
      case xs => List(xs.asTerm.underlyingArgument)
    ts.zip(names).map((t, n) => n.fold(t)(NamedArg(_, t)))
  }
  private def method(s: String) = s.split(" ").head
  def impl(q: Expr[Any], name: Expr[String], args: Expr[Seq[Any]])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    Select.overloaded(q.asTerm.underlyingArgument, method(name.valueOrAbort), Nil, terms(args, name.valueOrAbort)).asExpr
  }
  def implT[T: Type](q: Expr[Any], name: Expr[String], args: Expr[Seq[Any]])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    Select.overloaded(q.asTerm.underlyingArgument, method(name.valueOrAbort), List(TypeRepr.of[T]), terms(args, name.valueOrAbort)).asExpr
  }
  def implR[R: Type](q: Expr[Any], name: Expr[String], args: Expr[Seq[Any]])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    Select.overloaded(q.asTerm.underlyingArgument, method(name.valueOrAbort), Nil, terms(args, name.valueOrAbort), TypeRepr.of[R]).asExpr
  }
  def implC(q: Expr[Any], name: Expr[String], more: Expr[Int], args: Expr[Seq[Any]])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    Apply(Select.overloaded(q.asTerm.underlyingArgument, method(name.valueOrAbort), Nil, terms(args, name.valueOrAbort)), List(more.asTerm)).asExpr
  }
  def showImpl(q: Expr[Any], name: Expr[String], args: Expr[Seq[Any]])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    Expr(Select.overloaded(q.asTerm.underlyingArgument, method(name.valueOrAbort), Nil, terms(args, name.valueOrAbort)).show(using Printer.TreeShortCode))
  }
  def makeImpl[C: Type](args: Expr[Seq[Any]])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    Select.overloaded(New(TypeTree.of[C]), "<init>", Nil, terms(args, "")).asExpr
  }
  def makeTImpl[C: Type, T: Type](args: Expr[Seq[Any]])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    Select.overloaded(New(TypeTree.of[C]), "<init>", List(TypeRepr.of[T]), terms(args, "")).asExpr
  }
}
