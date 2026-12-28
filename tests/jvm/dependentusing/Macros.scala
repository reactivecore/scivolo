import scala.quoted.*

/** Macros that map lists through helpers with a `Quotes` parameter of their own. */
object Helpers {
  def strip(using Quotes)(t: quotes.reflect.Term): quotes.reflect.Term = {
    import quotes.reflect.*
    t match {
      case Inlined(_, Nil, inner) => strip(inner)
      case t                      => t
    }
  }

  def typed(using Quotes)(t: quotes.reflect.Term): (quotes.reflect.Term, quotes.reflect.TypeRepr) =
    (t, t.tpe.widen)

  def shown(args: Expr[Seq[Any]])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val as = args match { case Varargs(as) => as.toList.map(a => strip(a.asTerm)) }
    val terms: List[Term] = as
    val pairs = terms.map(t => typed(t))
    val types: List[TypeRepr] = pairs.map(_._2)
    val last = if terms.size > 1 then strip(terms(1)) else strip(terms.head)
    val term: Term = last
    Expr((terms.map(_.show) ++ types.map(_.show) :+ term.show).mkString(", "))
  }
}

inline def shown(inline args: Any*): String = ${ Helpers.shown('args) }
