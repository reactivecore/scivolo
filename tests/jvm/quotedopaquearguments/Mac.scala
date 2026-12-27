import scala.quoted.*

object M:
  opaque type O = Int
  val o: O = 4
  def matched(e: Expr[Any])(using Quotes): Expr[String] =
    e match
      case '{ $x: Int } => Expr("int")
      case '{ $x: List[Int] } => Expr("ints")
      case '{ $x: List[t] } => Expr("list of " + Type.show[t])
      case _ => Expr("other")
  def typed[T: Type](e: Expr[T])(using Quotes): Expr[String] =
    Expr(Type.show[T] + (if e.isExprOf[Int] then " int" else " no int"))
  inline def inlined(inline e: Any): String = ${ matched('e) }
  inline def value(e: Any): String = ${ matched('e) }
  inline def of[T](inline e: T): String = ${ typed('e) }

object N:
  inline def inlined(inline e: Any): String = ${ M.matched('e) }
  inline def value(e: Any): String = ${ M.matched('e) }
  inline def of[T](inline e: T): String = ${ M.typed('e) }
