import scala.quoted.*
object H:
  inline def is[T: Type, U: Type](x: Expr[T])(using Quotes): String = x match
    case '{ $y: U } => "is" + Type.show[U] + y.show.length.min(1)
    case _ => "not" + Type.show[U]
  inline def list[U: Type](x: Expr[Any])(using Quotes): String = x match
    case '{ List[U]($y) } => "list " + y.show
    case '{ Some[U]($y: U) } => "some " + y.show
    case '{ type t <: U; $z: List[t] } => "sub " + Type.show[t]
    case '{ $f: (U => t) } => "fun " + Type.show[t]
    case _ => "none " + Type.show[U]
  inline def tpe[T: Type, U: Type](using Quotes): String = Type.of[T] match
    case '[U] => "same"
    case '[Map[U, v]] => "map " + Type.show[v]
    case '[List[U]] => "list"
    case _ => "no"
  inline def nested[U: Type](x: Expr[Any])(using Quotes): String = x match
    case '{ ${ Sub(y) }: U } => "sub " + y
    case '{ (${ y }: U, $z: Any) } => "pair " + y.show
    case _ => "none"
  object Sub:
    def unapply(x: Expr[Any])(using Quotes): Option[String] = if x.show.contains("9") then Some("nine") else None
  inline def twice[U: Type](x: Expr[Any])(using Quotes): String = is[Any, List[U]](x) + is[Any, U](x)
  inline def hk[F[_]: Type](x: Expr[Any])(using Quotes): String = x match
    case '{ $y: F[Int] } => "hk"
    case _ => "nohk"
  inline def body[U: Type](x: Expr[Any])(using Quotes): String = x match
    case '{ $y: U } =>
      val z = '{ List[U]($y) }
      z.show.length.min(1).toString + (z match { case '{ $w: List[U] } => "list"; case _ => "?" })
    case _ => "none"
object M:
  def i[X: Type](x: Expr[Any])(using Quotes): Expr[String] =
    Expr(List(H.is[Any, Option[X]](x), H.is[Any, X](x), H.is[Any, Option[Int]](x), H.is[Any, Map[X, List[X]]](x), H.is[Any, X => Int](x), H.is[Any, X | String](x)).mkString(";"))
  inline def m[X](x: Any): String = ${ i[X]('x) }
  def l[X: Type](x: Expr[Any])(using Quotes): Expr[String] =
    Expr(List(H.list[Option[X]](x), H.list[X](x), H.nested[Option[X]](x), H.nested[X](x), H.twice[Option[X]](x), H.twice[X](x), H.body[Option[X]](x), H.body[X](x)).mkString(";"))
  inline def n[X](x: Any): String = ${ l[X]('x) }
  def t[X: Type, Y: Type](using Quotes): Expr[String] =
    Expr(List(H.tpe[X, Option[Y]], H.tpe[Option[X], Option[Y]], H.tpe[X, Y], H.tpe[X, (Y, Int)]).mkString(";"))
  inline def u[X, Y]: String = ${ t[X, Y] }
  def h[X: Type](x: Expr[Any])(using Quotes): Expr[String] =
    val inner = Type.of[X] match
      case '[Option[q]] => H.is[Any, List[q]](x) + H.list[List[q]](x)
      case '[q] => H.is[Any, List[q]](x) + H.list[List[q]](x)
    def loc[Z: Type] = H.is[Any, Option[Z]](x)
    Expr(H.hk[List](x) + ";" + H.hk[[a] =>> Map[X, a]](x) + ";" + inner + ";" + loc[X])
  inline def g[X](x: Any): String = ${ h[X]('x) }
