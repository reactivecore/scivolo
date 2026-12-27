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

  def h[X: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val t = TypeRepr.of[X]
    def line(p: TypeRepr) =
      s"${p.classSymbol.map(_.name)} ${p.typeSymbol.name} ${p.baseClasses.map(_.name).take(2).mkString(",")}"
    def parts(m: TypeRepr): List[TypeRepr] = m match
      case PolyType(_, bounds, r) => bounds ::: parts(r)
      case MethodType(_, params, r) => params ::: parts(r)
      case r => List(r)
    val methods = t.typeSymbol.declaredMethods.sortBy(_.name)
    Expr(methods.map(m => s"${m.name}: ${parts(t.memberType(m)).map(line).mkString("; ")}").mkString("\n"))
  inline def signatures[X]: String = ${ h[X] }

  def types[X: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val s = TypeRepr.of[X].typeSymbol
    Expr(s"${s.typeMembers.map(m => s"${m.name} of ${m.owner.name}")} ${s.declaredTypes.map(_.name)}")
  inline def typeMembers[X]: String = ${ types[X] }
