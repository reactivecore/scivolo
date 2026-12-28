import scala.quoted.*

object Places {
  /** The method that runs this call. */
  def here: String = Thread.currentThread.getStackTrace.apply(2).getMethodName

  /** A function of the macro's own as the value of a definition, both owned by the splice's owner. */
  inline def made: String = ${ madeImpl }
  def madeImpl(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val owner = Symbol.spliceOwner
    val function = Lambda(owner, MethodType(List("i"))(_ => List(TypeRepr.of[Int]), _ => TypeRepr.of[String]), (_, _) => '{ here }.asTerm)
    ValDef.let(owner, function)(f => '{ ${ f.asExprOf[Int => String] }(1) }.asTerm).asExprOf[String]
  }

  /** The argument as the value of two definitions. */
  inline def twice(inline x: String): String = ${ twiceImpl('x) }
  def twiceImpl(x: Expr[String])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val owner = Symbol.spliceOwner
    ValDef.let(owner, x.asTerm)(a => ValDef.let(owner, x.asTerm)(b => '{ ${ a.asExprOf[String] } + " " + ${ b.asExprOf[String] } }.asTerm)).asExprOf[String]
  }
}
