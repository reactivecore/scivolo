import scala.quoted.*

object M:
  opaque type O = Int
  opaque type B[A] = List[A]
  val o: O = 4
  def tyI[T: Type](using Quotes): Expr[String] =
    val a = Type.of[T] match { case '[O] => "O"; case _ => "no" }
    val b = Type.of[T] match { case '[B[t]] => "B " + Type.show[t]; case _ => "no" }
    val c = Type.of[T] match { case '[List[O]] => "LO"; case '[t] => "t" }
    Expr(a + " " + b + " " + c)
  inline def ty[T]: String = ${ tyI[T] }
  def exI(e: Expr[Any])(using Quotes): Expr[String] =
    e match
      case '{ $x: O } => Expr("O " + x.show)
      case '{ $x: B[t] } => Expr("B " + Type.show[t])
      case '{ List[O]($y) } => Expr("L " + y.show)
      case _ => Expr("no")
  inline def ex(inline e: Any): String = ${ exI('e) }
