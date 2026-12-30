import scala.quoted.*

object Names {
  /** The full names of the definitions in `x` and those of their owners up to the class. */
  inline def of(inline x: Any): String = ${ ofImpl('x) }
  def ofImpl(x: Expr[Any])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val names = List.newBuilder[String]
    val owners = new TreeTraverser {
      override def traverseTree(t: Tree)(owner: Symbol): Unit = {
        t match {
          case d: Definition =>
            val chain = Iterator.iterate(d.symbol)(_.owner).takeWhile(s => !s.isClassDef || s == d.symbol).map(_.name)
            names += s"${d.symbol.fullName} <${chain.mkString(" ")}>"
          case _ =>
        }
        super.traverseTree(t)(owner)
      }
    }
    owners.traverseTree(x.asTerm)(Symbol.spliceOwner)
    val made = Symbol.newVal(Symbol.spliceOwner, "made", TypeRepr.of[Int], Flags.EmptyFlags, Symbol.noSymbol)
    names += made.fullName
    names += Symbol.spliceOwner.fullName
    Expr(names.result().mkString("\n"))
  }
}
