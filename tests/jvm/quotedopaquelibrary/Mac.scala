import scala.quoted.*

trait Shown[A] { def show(a: A): String }
object Shown:
  given Shown[Int] = a => s"int $a"
  given Shown[String] = a => s"string $a"

object T:
  def refs[X: Type](x: Expr[X])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val int = TypeRepr.of[Int]
    val tpe = x.asTerm.tpe.widen
    val ref = tpe.typeSymbol.typeRef
    val matched = ref.asType match { case '[Int] => "Int"; case '[List[Int]] => "List"; case _ => "other" }
    val value = x match { case '{ $i: Int } => "Int"; case _ => "other" }
    Expr(s"${tpe =:= int} $value ${Expr.summon[X =:= Int].isDefined}; ${ref =:= int} $matched ${ref.dealias.show}")
  inline def ref[X](inline x: X): String = ${ refs('x) }

  def shownImpl[X: Type](x: Expr[X])(using Quotes): Expr[String] =
    import quotes.reflect.*
    TypeRepr.of[X].typeSymbol.typeRef.asType match
      case '[t] =>
        val given_ = Expr.summon[Shown[X]].map(s => '{ "own " + $s.show($x) })
        val under = Expr.summon[Shown[t]].map(s => '{ "underlying " + $s.show($x.asInstanceOf[t]) })
        given_.orElse(under).getOrElse('{ "none" })
  inline def shown[X](x: X): String = ${ shownImpl('x) }

  def directImpl[X: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val int = TypeRepr.of[Int]
    val tpe = TypeRepr.of[X]
    val matched = Type.of[X] match
      case '[Int] => "Int"
      case '[List[Int]] => "List"
      case '[(Int, t)] => "Pair"
      case _ => "other"
    Expr(s"${tpe =:= int} ${tpe.dealias =:= int} ${tpe <:< int} $matched")
  inline def direct[X]: String = ${ directImpl[X] }
  inline def directOf[X](inline x: X): String = ${ directImpl[X] }

  def membersImpl[X: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val int = TypeRepr.of[Int]
    def seen(t: TypeRepr): String = t match
      case MethodType(_, params, result) => params.map(seen).mkString("(", ",", ")") + seen(result)
      case ByNameType(result) => seen(result)
      case AppliedType(_, args) => args.map(seen).mkString("[", ",", "]")
      case _ => (t.widen =:= int).toString
    val tpe = TypeRepr.of[X]
    val names = List("id", "ids", "swap")
    Expr(names.flatMap(n => tpe.typeSymbol.declarations.find(_.name == n)).map(m => seen(tpe.memberType(m))).mkString(" "))
  inline def members[X]: String = ${ membersImpl[X] }
