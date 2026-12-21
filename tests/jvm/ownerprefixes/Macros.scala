import scala.quoted.*

object Macros {
  /** How the prefix of `T` and the owner of its class compare, as shapeless' `Typeable` does. */
  inline def prefix[T]: String = ${ impl[T] }
  def impl[T: Type](using Quotes): Expr[String] = {
    import quotes.reflect.*
    def module(s: Symbol): Symbol = if (s.flags.is(Flags.Module)) s.companionModule else s

    val text = TypeRepr.of[T].dealias match {
      case tp: TypeRef =>
        val owner = tp.typeSymbol.owner
        val (kind, prefix) = tp.qualifier match {
          case q: ThisType => ("this", q.tref.typeSymbol)
          case q: TermRef  => ("term", q.termSymbol)
          case q           => ("other", q.typeSymbol)
        }
        s"$kind $prefix, owner $owner, ${module(prefix)}: ${prefix == owner} ${module(prefix) == module(owner)}"
      case o => o.show
    }
    Expr(text)
  }

  inline def rebuilt[T](inline make: T): T = ${ rebuiltImpl[T]('make) }
  def rebuiltImpl[T: Type](make: Expr[T])(using Quotes): Expr[T] = {
    import quotes.reflect.*
    val tp = TypeRepr.of[T].asInstanceOf[TypeRef]
    tp.qualifier.select(tp.typeSymbol).asType match {
      case '[t] => '{ List[t](${ make.asExprOf[t] }).head }.asExprOf[T]
    }
  }
}
