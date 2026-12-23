import scala.quoted.*

object Pos {
  inline def unapply(e: Expr[Int])(using Quotes): Option[Int] = e.value.filter(_ > 0)
}

object Shared {
  transparent inline def direct(inline x: Any)(using q: Quotes): String =
    '{ 1 } match {
      case '{ 1 } => "one"
      case _      => "other"
    }

  transparent inline def kind(e: Expr[Any])(using q: Quotes): String =
    e match {
      case '{ ($s: String).length } => "length of " + s.show
      case '{ $x: Int }             => "int " + x.show
      case '{ $y: t }               => "other " + Type.show[t]
    }

  transparent inline def swap(e: Expr[Any])(using q: Quotes): Expr[Any] =
    e match {
      case '{ ($a: ta, $b: tb) } => '{ ($b: tb, $a: ta) }
      case _                     => '{ "no pair" }
    }

  transparent inline def pair(e: Expr[Any])(using q: Quotes): String =
    e match {
      case '{ ($a: t, $b: u) } =>
        val inner = b match {
          case '{ $c: t } => "inner " + Type.show[t]
          case _          => "inner none"
        }
        Type.show[t] + " " + Type.show[u] + " " + inner
      case '{ $y: t } if Type.show[t] == "scala.Int" => "guarded int"
      case _                                          => "no pair"
    }

  transparent inline def isT[T](e: Expr[Any])(using q: Quotes, tt: Type[T]): String =
    e match {
      case '{ $x: T } => "is " + Type.show[T]
      case _          => "not " + Type.show[T]
    }

  transparent inline def absOf(e: Expr[Int])(using q: Quotes): String =
    e match {
      case '{ scala.math.abs(${ Pos(n) }: Int) } => "inline pos " + n
      case _                                     => "inline other"
    }
}

object Macros {
  def directImpl(using Quotes): Expr[String] = Expr(Shared.direct(0))
  inline def direct: String = ${ directImpl }

  def kindImpl(e: Expr[Any])(using Quotes): Expr[String] = Expr(Shared.kind(e))
  inline def kind(inline e: Any): String = ${ kindImpl('e) }

  def swapImpl(e: Expr[Any])(using Quotes): Expr[Any] = Shared.swap(e)
  transparent inline def swap(inline e: Any): Any = ${ swapImpl('e) }

  def pairsImpl(e: Expr[Any], f: Expr[Any])(using Quotes): Expr[String] =
    Expr(Shared.pair(e) + " | " + Shared.pair(f))
  inline def pairs(inline e: Any, inline f: Any): String = ${ pairsImpl('e, 'f) }

  def isAImpl[U: Type](e: Expr[Any])(using Quotes): Expr[String] = Expr(Shared.isT[U](e))
  inline def isA[U](inline e: Any): String = ${ isAImpl[U]('e) }

  def absImpl(e: Expr[Int])(using Quotes): Expr[String] = e match {
    case '{ scala.math.abs(${ Pos(n) }: Int) } => Expr("direct pos " + n + ", " + Shared.absOf(e))
    case _                                     => Expr("direct other, " + Shared.absOf(e))
  }
  inline def abs(inline e: Int): String = ${ absImpl('e) }
}
