import scala.quoted.*

object T:
  private def one[X: Type](q: String)(using Quotes): String =
    import quotes.reflect.*
    val t = TypeRepr.of[X]
    def at(name: String) = Symbol.requiredClass(name)
    def names(l: List[Symbol]) = l.map(_.name).mkString(",")
    q match
      case "typeSymbol" => t.typeSymbol.fullName
      case "classSymbol" => t.classSymbol.map(_.fullName).toString
      case "termSymbol" => t.termSymbol.toString
      case "baseClasses" => names(t.baseClasses)
      case "baseType" =>
        List("scala.Any", "scala.AnyVal", "scala.Int", "scala.collection.Iterable", "scala.collection.immutable.List")
          .map(c => t.baseType(at(c)) match { case r if r.typeSymbol.isNoSymbol => "-"; case r => r.show }).mkString(";")
      case "derivesFrom" =>
        List("scala.Any", "scala.AnyVal", "scala.Int", "scala.collection.Iterable").map(c => t.derivesFrom(at(c))).mkString(",")
      case "dealias" => t.dealias.show
      case "keepOpaques" => t.dealiasKeepOpaques.show
      case "widen" => t.widen.show + " " + t.widenTermRefByName.show + " " + t.widenByName.show
      case "simplified" => t.simplified.show
      case "show" => t.show
      case "typeArgs" => t.typeArgs.map(_.show).mkString(",")
      case "conforms" => List(t <:< TypeRepr.of[Int], TypeRepr.of[Int] <:< t, t =:= TypeRepr.of[Int], t <:< TypeRepr.of[AnyVal], t <:< TypeRepr.of[Iterable[Int]], TypeRepr.of[List[Int]] <:< t).mkString(",")
      case "same" => List(t =:= t.dealias, t <:< t.dealias, t.dealias <:< t, t =:= t.dealiasKeepOpaques).mkString(",")
      case "members" =>
        val s = t.typeSymbol
        names(s.methodMember("toDouble")) + ";" + names(s.methodMember("head")) + ";" + s.declaredMethods.size + ";" + s.isAliasType + s.isAbstractType + s.isClassDef + s.flags.is(Flags.Opaque)
      case "classMembers" => t.classSymbol.map(s => names(s.methodMember("toDouble").distinctBy(_.name)) + ";" + names(s.methodMember("head"))).toString
      case "asType" => t.asType match
        case '[Int] => "Int"
        case '[List[a]] => "List " + TypeRepr.of[a].show
        case '[Iterable[a]] => "Iterable " + TypeRepr.of[a].show
        case '[AnyVal] => "AnyVal"
        case '[a] => "other"
      case "tag" => Type.of[X] match
        case '[Int] => "Int"
        case '[List[a]] => "List"
        case '[AnyVal] => "AnyVal"
        case _ => "other"
      case "ref" => t match
        case TypeRef(p, n) => "TypeRef " + p.show + " " + n
        case AppliedType(c, a) => "Applied " + c.show + " " + a.map(_.show)
        case _ => "other"
      case "opaque" => t match
        case r: TypeRef => r.isOpaqueAlias.toString
        case _ => "-"

  private def ask[X: Type](q: Expr[String])(using Quotes): Expr[String] =
    val n = q.valueOrAbort
    Expr(n + ": " + one[X](n))

  inline def q[X](inline n: String): String = ${ ask[X]('n) }

  inline def all[X]: List[String] = List(
    q[X]("typeSymbol"), q[X]("classSymbol"), q[X]("termSymbol"), q[X]("baseClasses"), q[X]("baseType"), q[X]("derivesFrom"),
    q[X]("dealias"), q[X]("keepOpaques"), q[X]("widen"), q[X]("simplified"), q[X]("show"), q[X]("typeArgs"), q[X]("conforms"),
    q[X]("same"), q[X]("members"), q[X]("classMembers"), q[X]("asType"), q[X]("tag"), q[X]("ref"), q[X]("opaque"))
  def p(n: String, l: List[String]) = l.foreach(s => println(n + " " + s))
