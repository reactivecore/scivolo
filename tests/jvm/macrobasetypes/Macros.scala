// `TypeRepr.baseType` of a class the type does not derive from is dotty's `NoType` (#1208).
package macrobasetypes

import scala.quoted.*
import scala.util.Try as Attempt

trait Scoped[A]

object Macros {
  inline def scoped[T]: String = ${ scopedImpl[T] }
  def scopedImpl[T: Type](using Quotes): Expr[String] = {
    import quotes.reflect.*
    TypeRepr.of[T].baseType(TypeRepr.of[Scoped].typeSymbol) match {
      case AppliedType(_, List(a)) => Expr("scoped " + a.show)
      case other                   => Expr("none")
    }
  }

  inline def scopedLambda[F[_]]: String = ${ scopedLambdaImpl[F] }
  def scopedLambdaImpl[F[_]: Type](using Quotes): Expr[String] = {
    import quotes.reflect.*
    TypeRepr.of[F].baseType(TypeRepr.of[Scoped].typeSymbol) match {
      case AppliedType(_, List(a)) => Expr("scoped " + a.show)
      case other                   => Expr("none")
    }
  }

  inline def ask[T]: String = ${ impl[T] }
  def impl[T: Type](using Quotes): Expr[String] = {
    import quotes.reflect.*
    val t = TypeRepr.of[T]
    val none = t.baseType(TypeRepr.of[Scoped].typeSymbol)
    val again = t.baseType(TypeRepr.of[List].typeSymbol)
    def q(name: String)(a: => Any): String = name + ": " + Attempt(a.toString).fold(e => e.getClass.getSimpleName, identity)
    val out = List(
      q("== self")(none == again),
      q("=:= self")(none =:= again),
      q("<:< any")(none <:< TypeRepr.of[Any]),
      q("<:< T")(none <:< t),
      q("T <:< none")(t <:< none),
      q("Nothing <:< none")(TypeRepr.of[Nothing] <:< none),
      q("T =:= none")(t =:= none),
      q("typeSymbol")(none.typeSymbol.isNoSymbol),
      q("termSymbol")(none.termSymbol.isNoSymbol),
      q("classSymbol")(none.classSymbol),
      q("typeArgs")(none.typeArgs),
      q("baseClasses")(none.baseClasses),
      q("derivesFrom")(none.derivesFrom(TypeRepr.of[Scoped].typeSymbol)),
      q("dealias")(none.dealias == none),
      q("widen")(none.widen == none),
      q("simplified")(none.simplified == none),
      q("baseType")(none.baseType(TypeRepr.of[Scoped].typeSymbol) == none),
      q("isSingleton")(none.isSingleton),
      q("isFunctionType")(none.isFunctionType),
      q("toString")(none),
      q("match")(none match { case _: TypeRef => "ref"; case _: AppliedType => "applied"; case NoPrefix() => "prefix"; case _: TermRef => "term"; case _ => "other" }),
      q("show")(none.show),
      q("structure")(none.show(using Printer.TypeReprStructure)),
    )
    Expr(out.mkString("\n"))
  }
}
