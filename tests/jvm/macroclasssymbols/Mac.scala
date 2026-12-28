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

  def ofPrefix[X: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val TypeRef(p, _) = TypeRepr.of[X]: @unchecked
    Expr(s"${p.classSymbol.map(_.fullName)} ${p.typeSymbol.fullName} ${p.baseClasses.map(_.name)}")
  inline def prefix[X]: String = ${ ofPrefix[X] }

  def ofCases[X <: AnyKind: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val TypeLambda(_, _, MatchType(_, _, cases)) = TypeRepr.of[X]: @unchecked
    Expr(cases.map(c => s"${c.classSymbol.map(_.fullName)} ${c.typeSymbol.name} ${c.baseClasses.size}").toString)
  inline def cases[X <: AnyKind]: String = ${ ofCases[X] }

  def ofApplied[X: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val cls = TypeRepr.of[X].typeSymbol
    val poly = cls.typeRef.memberType(cls.primaryConstructor)
    val PolyType(_, _, method @ MethodType(_, _, evidences)) = poly: @unchecked
    Expr(List(poly, method, evidences).map { c =>
      val t = c.appliedTo(TypeRepr.of[Int])
      s"${t.classSymbol.map(_.name)} ${t.typeSymbol.exists} ${t.baseClasses.map(_.name)}"
    }.mkString("; "))
  inline def appliedMethods[X]: String = ${ ofApplied[X] }
