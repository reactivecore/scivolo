import scala.quoted.*

object ShowTypes:
  inline def show(inline x: Any): List[String] = ${ impl('x) }

  def impl(x: Expr[Any])(using Quotes): Expr[List[String]] =
    import quotes.reflect.*
    var pkg = Symbol.spliceOwner
    while !pkg.isPackageDef do pkg = pkg.owner
    val prefix = pkg.fullName + "."
    val acc = new TreeAccumulator[List[String]]:
      def foldTree(seen: List[String], tree: Tree)(owner: Symbol): List[String] =
        val here = tree match
          case t: Term if t.tpe.show.contains("Result") => List(t.tpe.show.replace(prefix, ""))
          case _ => Nil
        foldOverTree(seen ++ here, tree)(owner)
    Expr(acc.foldTree(Nil, x.asTerm)(Symbol.spliceOwner).distinct)
