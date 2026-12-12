import scala.quoted.*

object Children:
  transparent inline def names[T]: String = ${ namesImpl[T] }

  def namesImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(TypeRepr.of[T].typeSymbol.children.map(_.name).mkString(","))

  inline def refuseIfChildren[T]: Int = ${ refuseIfChildrenImpl[T] }

  def refuseIfChildrenImpl[T: Type](using Quotes): Expr[Int] =
    import quotes.reflect.*
    if TypeRepr.of[T].typeSymbol.children.nonEmpty then report.errorAndAbort("has children")
    Expr(0)

/** Replaces the body of `def names(t: X): String` with the names of the children of `X`. */
@scala.annotation.experimental
class kids extends scala.annotation.MacroAnnotation:
  def transform(using Quotes)(definition: quotes.reflect.Definition, companion: Option[quotes.reflect.Definition]): List[quotes.reflect.Definition] =
    import quotes.reflect.*
    definition match
      case DefDef(name, params @ List(TermParamClause(List(p))), tpt, Some(_)) =>
        val names = p.tpt.tpe.typeSymbol.children.map(_.name).mkString(",")
        List(DefDef.copy(definition)(name, params, tpt, Some(Literal(StringConstant(names)))))
      case _ =>
        report.error("kids only on def names(t: X): String")
        List(definition)
