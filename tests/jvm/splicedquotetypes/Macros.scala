import scala.quoted.*

class Cell[A](val value: A)
trait Wrap[F[_], A] { def get: F[A] }
object Wrap {
  def of[F[_], A](x: F[A]): Wrap[F, A] = new Wrap[F, A] { def get: F[A] = x }
}

object Macros {
  def id[A](x: A): A = x

  inline def kind[T](inline x: T): String = ${ kindImpl[T]('x) }

  def kindImpl[T: Type](x: Expr[T])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val t = '{ id($x) }.asTerm.tpe.widen
    Expr(if t.typeSymbol == defn.IntClass then "int" else s"other: ${t.typeSymbol.name}")
  }

  inline def nested[T](inline x: T): String = ${ nestedImpl[T]('x) }

  def nestedImpl[T: Type](x: Expr[T])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val t = '{ List(id($x)) }.asTerm.tpe.widen
    val same = t == TypeRepr.of[List[T]]
    val args = t.typeArgs.map(a => a.typeSymbol.name + (a == TypeRepr.of[T]))
    Expr(s"${t.show} $same $args ${t.show(using Printer.TypeReprStructure)}")
  }

  inline def two[A, B](inline a: A, inline b: B): String = ${ twoImpl[A, B]('a, 'b) }

  def twoImpl[A: Type, B: Type](a: Expr[A], b: Expr[B])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val t = '{ (id($a), Map($b -> new Cell[A]($a))) }.asTerm.tpe.widen
    Expr(s"${t.show} ${t.typeSymbol.name} ${t.typeArgs.map(_.typeSymbol.name)} ${t =:= TypeRepr.of[(A, Map[B, Cell[A]])]}")
  }

  inline def higher[F[_], A](inline x: F[A]): String = ${ higherImpl[F, A]('x) }

  def higherImpl[F[_]: Type, A: Type](x: Expr[F[A]])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val t = '{ id($x) }.asTerm.tpe.widen
    val w = '{ Wrap.of[F, A]($x).get }.asTerm.tpe.widen
    val v = '{ Wrap.of[F, A]($x) }.asTerm.tpe.widen
    Expr(s"${t.show} ${t.typeSymbol.name} ${t == TypeRepr.of[F[A]]} | ${w.show} ${w.typeSymbol.name} | ${v.show} ${v.typeArgs.map(_.show)}")
  }

  inline def locals[T](inline x: T): String = ${ localsImpl[T]('x) }

  def localsImpl[T: Type](x: Expr[T])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val q = '{
      val one: T = $x
      def again(y: T): List[T] = List(y, one)
      class Keep(val kept: T) extends Cell[T](kept) { def all: Option[T] = Some(kept) }
      type Alias = List[T]
      (again(one), new Keep(one).all): (Alias, Option[T])
    }
    val found = List.newBuilder[String]
    new TreeTraverser {
      override def traverseTree(tree: Tree)(owner: Symbol): Unit = {
        tree match
          case d: ValDef =>
            found += s"${d.name}: ${d.tpt.tpe.show} ${d.tpt.tpe.typeSymbol.name} ${d.symbol.termRef.widen.show} ${d.symbol.termRef.widen.typeSymbol.name}"
          case d: DefDef =>
            found += s"${d.name} ${d.returnTpt.tpe.show} ${d.symbol.termRef.widen.show}"
          case c: ClassDef =>
            val m = c.symbol.methodMember("all").head
            found += s"${c.name} ${c.symbol.typeRef.baseType(TypeRepr.of[Cell[Any]].typeSymbol).show} ${c.symbol.typeRef.memberType(m).show} ${c.parents.collect { case p: Term => p.tpe.show }}"
          case t: TypeDef => found += s"${t.name} ${t.rhs match { case r: TypeTree => r.tpe.show; case _ => "" }}"
          case _ => ()
        super.traverseTree(tree)(owner)
      }
    }.traverseTree(q.asTerm)(Symbol.spliceOwner)
    Expr(found.result().mkString("; "))
  }

  inline def inType[T]: String = ${ inTypeImpl[T] }

  def inTypeImpl[T: Type](using Quotes): Expr[String] = {
    import quotes.reflect.*
    def elem[E: Type]: String = {
      val l = TypeRepr.of[Map[E, List[E]]]
      val n = Type.of[Option[E]] match { case '[Option[t]] => TypeRepr.of[t].show + TypeRepr.of[List[t]].typeArgs.head.typeSymbol.name }
      s"${l.show} ${l.typeArgs.head.typeSymbol.name} $n"
    }
    Expr(elem[T] + " " + elem[List[T]])
  }

  inline def patterns[T](inline x: T): String = ${ patternsImpl[T]('x) }

  def patternsImpl[T: Type](x: Expr[T])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val lists = '{ List(id($x)) }
    val a = lists match
      case '{ $l: List[t] } =>
        val inner = '{ $l.head }.asTerm.tpe.widen
        val opt = '{ Option($l.head) }.asTerm.tpe.widen
        s"${inner.show} ${inner.typeSymbol.name} ${opt.show} ${opt.typeArgs.head.typeSymbol.name} ${TypeRepr.of[t].typeSymbol.name}"
    val b = lists match
      case '{ List($y: t) } => TypeRepr.of[t].show + y.asTerm.tpe.widen.show
      case _ => "none"
    val c = '{ id($x) }.asExprOf[T].asTerm.tpe.widen
    val d = '{ (z: T) => id[T](z) }.asTerm.tpe.widen
    val e = '{ new Cell[T]($x).value }.asTerm.tpe.widen
    Expr(s"$a | $b | ${c.show} ${c.typeSymbol.name} | ${d.show} ${d.typeArgs.map(_.typeSymbol.name)} | ${e.show} ${e.typeSymbol.name}")
  }

  inline def staged[T](inline x: T): String = ${ stagedImpl[T]('x) }

  def stagedImpl[T: Type](x: Expr[T])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val outer = '{ val y = id($x); ${ val t = 'y.asTerm.tpe.widen; Expr(t.show + t.typeSymbol.name) } }
    val q = '{ def poly[Z](z: Z): (Z, T) = (z, $x); poly[List[T]](List($x)) }
    val t = q.asTerm.tpe.widen
    '{ $outer + ${ Expr(" " + t.show + t.typeArgs.map(_.typeSymbol.name) + q.show) } }
  }
}
