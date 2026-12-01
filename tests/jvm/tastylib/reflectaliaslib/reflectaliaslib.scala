package reflectaliaslib

import scala.quoted.*

object M:
  inline def info[T <: AnyKind]: String = ${ infoImpl[T] }
  def infoImpl[T <: AnyKind: Type](using q: Quotes): Expr[String] =
    import q.reflect.*
    val s = TypeRepr.of[T].typeSymbol
    val types = s.declaredTypes.map(_.name).mkString(",")
    val fields = s.declaredFields.map(_.name).mkString(",")
    val companions = s.declaredTypes.filter(_.isClassDef).map(c => (c.companionModule, c.companionClass))
    val listed = companions.forall((m, c) => !m.exists || s.declarations.contains(m) && s.declarations.contains(c))
    Expr(s"${s.fullName} alias=${s.isAliasType} declaredTypes=$types declaredFields=$fields listed=$listed")
