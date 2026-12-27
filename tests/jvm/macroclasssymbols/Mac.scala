import scala.quoted.*

object T:
  def f[X <: AnyKind: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val t = TypeRepr.of[X]
    val bases = t.baseClasses.map(_.name)
    Expr(s"${t.classSymbol.map(_.name)} ${t.typeSymbol.name} ${bases.take(4)} ${bases.size}")
  inline def m[X <: AnyKind]: String = ${ f[X] }

  def g[X: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val s = TypeRepr.of[X] match
      case AppliedType(c, _) => c.typeSymbol
      case t: TermRef => t.termSymbol
      case t => t.typeSymbol
    def n(l: List[Symbol]) = l.map(_.name).distinct.sorted.take(5).mkString(",") + "/" + l.size
    Expr(List(s.name, n(s.typeMembers), n(s.declaredTypes), n(List(s.typeMember("A"))), n(s.fieldMembers), n(s.declaredFields),
      n(s.methodMember("head")), n(s.declaredMethods), n(s.declarations), n(s.declaredMethod("head"))).mkString(" "))
  inline def members[X]: String = ${ g[X] }
