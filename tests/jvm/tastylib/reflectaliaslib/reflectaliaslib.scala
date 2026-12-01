package reflectaliaslib

import scala.quoted.*

object M:
  inline def info[T <: AnyKind]: String = ${ infoImpl[T] }
  def infoImpl[T <: AnyKind: Type](using q: Quotes): Expr[String] =
    import q.reflect.*
    val s = TypeRepr.of[T].typeSymbol
    val types = s.declaredTypes.map(_.name).mkString(",")
    val fields = s.declaredFields.map(_.name).mkString(",")
    Expr(s"${s.fullName} alias=${s.isAliasType} declaredTypes=$types declaredFields=$fields")
