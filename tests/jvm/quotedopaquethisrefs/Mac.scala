import scala.quoted.*

trait Shown[A] { def text: String }
object Shown { given Shown[Int] with { def text = "int" } }

object T:
  def described(using Quotes)(t: quotes.reflect.TypeRepr): String =
    import quotes.reflect.*
    val base = t.baseType(Symbol.requiredClass("scala.AnyVal"))
    val as = t.asType match { case '[Int] => "Int"; case '[String] => "String"; case _ => "other" }
    s"${t.dealias.show} ${if base.typeSymbol.isNoSymbol then "-" else base.show} ${t =:= TypeRepr.of[Int]} $as"

  def refs[X: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val x = TypeRepr.of[X]
    val ref = x.typeSymbol.typeRef
    Expr(s"${described(x)}; ${described(ref)}; ${x =:= ref}")
  inline def ref[X]: String = ${ refs[X] }
  transparent inline def transparentRef[X]: String = ${ refs[X] }

  def summoned[X: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    TypeRepr.of[X].typeSymbol.typeRef.asType match
      case '[t] =>
        val shown = Expr.summon[Shown[t]].map(e => '{ $e.text }).getOrElse('{ "none" })
        val same = Expr(Expr.summon[t =:= Int].isDefined)
        val direct = Expr(Expr.summon[Shown[X]].isDefined)
        '{ $shown + " " + $same + " " + $direct }
  inline def summon[X]: String = ${ summoned[X] }
  transparent inline def transparentSummon[X]: String = ${ summoned[X] }
