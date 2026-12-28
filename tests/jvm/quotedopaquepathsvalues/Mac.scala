import scala.quoted.*
trait Show[A] { def show(a: A): String }
object Show { given Show[Int] = new Show[Int] { def show(a: Int) = "i" + a } }
object T:
  def plus[X: Type](x: Expr[X])(using Quotes): Expr[Int] = x match
    case '{ $y: Int } => '{ val z: Int = $y; z + 1 }
    case _ => '{ -1 }
  inline def inc[X](x: X): Int = ${ plus('x) }
  def cast[X: Type](x: Expr[X])(using Quotes): Expr[Int] =
    if x.isExprOf[Int] then x.asExprOf[Int] else '{ -2 }
  inline def as[X](x: X): Int = ${ cast('x) }
  def back[X: Type](using Quotes): Expr[X] = Type.of[X] match
    case '[Int] => '{ 7 }.asExprOf[X]
    case _ => '{ null.asInstanceOf[X] }
  inline def mk[X]: X = ${ back[X] }
  def sh[X: Type](x: Expr[X])(using Quotes): Expr[String] = Expr.summon[Show[X]] match
    case Some(s) => '{ $s.show($x) }
    case None => Expr("no Show")
  inline def show[X](x: X): String = ${ sh('x) }
  def deco[X: Type](x: Expr[X])(using Quotes): Expr[String] =
    import quotes.reflect.*
    TypeRepr.of[X].asType match
      case '[t & Int] => Expr("and " + Type.show[t])
      case '[Option[t]] => Expr("opt " + Type.show[t])
      case _ => Expr("other")
  inline def dec[X](x: X): String = ${ deco('x) }
  transparent inline def tinc[X](x: X): Any = ${ tplus('x) }
  def tplus[X: Type](x: Expr[X])(using Quotes): Expr[Any] = x match
    case '{ $y: Int } => '{ $y + 1 }
    case '{ $y: List[Int] } => '{ $y.map(_ + 1) }
    case _ => Expr("other")
class Conv(val s: String)
