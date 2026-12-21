import scala.quoted.*

object Macros {
  inline def copy[A](inline a: A): A = ${ copyImpl[A]('a) }
  def copyImpl[A: Type](a: Expr[A])(using Quotes): Expr[A] = {
    import quotes.reflect.*
    new TreeMap {}.transformTerm(a.asTerm)(Symbol.spliceOwner).asExprOf[A]
  }

  inline def kinds(inline a: Any): String = ${ kindsImpl('a) }
  def kindsImpl(a: Expr[Any])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    var found = List.empty[String]
    new TreeTraverser {
      override def traverseTree(tree: Tree)(owner: Symbol): Unit = {
        tree match {
          case t: TypeBind          => found ::= "TypeBind"
          case b: Bind              => found ::= "Bind"
          case _: WildcardTypeTree  => found ::= "WildcardTypeTree"
          case Ident("_")           => found ::= "Wildcard"
          case _                    =>
        }
        super.traverseTree(tree)(owner)
      }
    }.traverseTree(a.asTerm)(Symbol.spliceOwner)
    Expr(found.reverse.mkString(" "))
  }
}
