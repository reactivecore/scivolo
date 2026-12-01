import scala.compiletime.testing.Error
import scala.quoted.*

object Shape:
  inline def of(inline errors: List[Error]): String = ${ ofImpl('errors) }

  def ofImpl(errors: Expr[List[Error]])(using Quotes): Expr[String] =
    import quotes.reflect.*
    errors.asTerm.underlyingArgument match
      case Apply(TypeApply(Select(Ident("List"), "apply"), _), List(seq)) =>
        val Varargs(values) = seq.asExprOf[Seq[Error]]: @unchecked
        Expr(s"List.apply of ${values.size}, a Seq: ${seq.tpe <:< TypeRepr.of[Seq[Error]]}")
      case _ => Expr("other")
