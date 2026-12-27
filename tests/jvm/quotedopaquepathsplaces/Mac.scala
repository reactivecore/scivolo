package p
import scala.quoted.*
trait TC[A] { def n: String }
class Box[A]
object T:
  def k[X: Type](using Quotes): Expr[String] =
    val r = Type.of[X] match
      case '[Int] => "Int"
      case '[String] => "String"
      case '[List[Int]] => "List[Int]"
      case '[Box[Int]] => "Box[Int]"
      case '[List[t]] => "List[" + Type.show[t] + "]"
      case '[Box[t]] => "Box[" + Type.show[t] + "]"
      case _ => "other"
    Expr(r)
  inline def kind[X]: String = ${ k[X] }

  def r[A: Type, B: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val (a, b) = (TypeRepr.of[A], TypeRepr.of[B])
    Expr(List(a =:= b, a <:< b, b <:< a).map(if _ then "1" else "0").mkString)
  inline def rel[A, B]: String = ${ r[A, B] }

  def s[X: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val a = Implicits.search(TypeRepr.of[TC[X]]) match
      case x: ImplicitSearchSuccess => x.tree.symbol.name
      case _ => "none"
    val b = Expr.summon[TC[X]].isDefined
    val c = Expr.summon[X =:= Int].isDefined
    Expr(s"$a/$b/$c")
  inline def search[X]: String = ${ s[X] }

  def e[X: Type](x: Expr[X])(using Quotes): Expr[String] =
    val r = x match
      case '{ $y: Int } => "Int"
      case '{ $y: String } => "String"
      case '{ $y: List[Int] } => "List[Int]"
      case _ => "other"
    Expr(r + "/" + x.isExprOf[Int])
  inline def expr[X](x: X): String = ${ e[X]('x) }

  def d[X: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val t = TypeRepr.of[X]
    Expr(s"${t.show} ${t.dealias.show} ${t.widen.show} ${t.typeSymbol.name} ${t.baseClasses.map(_.name).mkString(",")} ${t <:< TypeRepr.of[AnyVal]}")
  inline def desc[X]: String = ${ d[X] }

  def sm[X: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val t = TypeRepr.of[X]
    Expr(List(t =:= TypeRepr.of[Int], t.simplified =:= TypeRepr.of[Int], t.dealias =:= TypeRepr.of[Int],
      TypeRepr.of[List].appliedTo(t) <:< TypeRepr.of[List[Int]], TypeRepr.of[Int] <:< t, OrType(t, TypeRepr.of[String]) <:< TypeRepr.of[Int | String]).map(if _ then "1" else "0").mkString)
  inline def made[X]: String = ${ sm[X] }
