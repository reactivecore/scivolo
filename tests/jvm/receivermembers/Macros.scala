import scala.annotation.experimental
import scala.quoted.*

trait Base { def inherited(k: Int): Int }
trait All extends Base {
  def get: Int
  def wide: Long
  def unit(): Unit
  def f(x: Int): String
  def f(x: String): String
  def f(x: Int, y: Int): String
  def id[T](t: T): T
  def curried(a: Int)(b: String): String
  val w: Double
  val s: String
}
abstract class Cls { def get: Int; def name(p: String): String }
trait Gen[A] { def make(a: A): A; def list(as: List[A]): Int }

trait Num { def n: Int }
object Seven extends Num { def n = 7 }
object Help { def use[A](a: A)(f: A => Int): Int = f(a) }

@experimental
object Proxies {
  /** A subclass of `A` whose methods and values are those of `service`. */
  inline def of[A](inline service: A): A = ${ impl[A]('service) }

  def impl[A: Type](service: Expr[A])(using Quotes): Expr[A] = {
    import quotes.reflect.*
    val tpe = TypeRepr.of[A]
    val base = tpe.typeSymbol
    val methods = base.methodMembers.filter(_.flags.is(Flags.Deferred)).sortBy(m => m.name + m.signature)
    val fields = base.fieldMembers.filter(_.flags.is(Flags.Deferred)).sortBy(_.name)
    def decls(cls: Symbol) =
      methods.map(m => Symbol.newMethod(cls, m.name, tpe.memberType(m), Flags.Override, Symbol.noSymbol)) :::
        fields.map(f => Symbol.newVal(cls, f.name, tpe.memberType(f), Flags.Override, Symbol.noSymbol))
    val isTrait = base.flags.is(Flags.Trait)
    val parents = if (isTrait) List(TypeTree.of[Object], TypeTree.of[A]) else List(TypeTree.of[A])
    val cls = Symbol.newClass(Symbol.spliceOwner, "Proxy", parents.map(_.tpe), decls, None)

    val defs = cls.declaredMethods.map { m =>
      DefDef(m, clauses => {
        val targs = clauses.flatten.collect { case t: TypeTree => t.tpe }
        val args = clauses.map(_.collect { case t: Term => t }).zip(clauses).collect { case (ts, c) if ts.size == c.size => ts }
        Some(service.asTerm.select(m).appliedToTypes(targs).appliedToArgss(args))
      })
    }
    val vals = cls.declaredFields.filter(_.flags.is(Flags.Override)).map(f => ValDef(f, Some(service.asTerm.select(f))))
    val calls = parents.map(t => if (t.tpe.typeSymbol.flags.is(Flags.Trait)) t else Apply(Select(New(t), t.tpe.typeSymbol.primaryConstructor), Nil))
    val made = Typed(Apply(Select(New(TypeIdent(cls)), cls.primaryConstructor), Nil), TypeTree.of[A])
    Block(List(ClassDef(cls, calls, vals ::: defs)), made).asExprOf[A]
  }
}

@experimental
object Receivers {
  inline def lambda(inline x: Num): Int = ${ impl('x, "lambda") }
  inline def kept(inline x: Num): Int = ${ impl('x, "kept") }
  inline def quoted(inline x: Num): Int = ${ impl('x, "quoted") }

  /** `n` of a class made as a subclass of `Num`, selected on a parameter of type `Num`. */
  def impl(x: Expr[Num], how: String)(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    val (cls, clsDef) = made("Made")
    val n = cls.declaredMethod("n").head
    val apply = TypeRepr.of[Any => Any].typeSymbol.methodMember("apply").head
    val num = TypeRepr.of[Num]
    def function(owner: Symbol) = Lambda(owner, MethodType(List("p"))(_ => List(num), _ => TypeRepr.of[Int]), {
      case (_, List(p)) => p.asInstanceOf[Term].select(n)
      case _ => report.errorAndAbort("parameters")
    })
    val body = how match {
      case "lambda" => function(Symbol.spliceOwner).select(apply).appliedTo(x.asTerm)
      case "kept" => ValDef.let(Symbol.spliceOwner, function(Symbol.spliceOwner))(_.select(apply).appliedTo(x.asTerm))
      case "quoted" => '{ Help.use[Num]($x)((p: Num) => ${ 'p.asTerm.select(n).asExprOf[Int] }) }.asTerm
    }
    Block(List(clsDef), body).asExprOf[Int]
  }

  /** Members of a value and of the `this` of the class made, and the owners of the members selected. */
  inline def own: String = ${ ownImpl }

  def ownImpl(using Quotes): Expr[String] = {
    import quotes.reflect.*
    val (cls, clsDef) = made("Own")
    val n = cls.declaredMethod("n").head
    val twice = cls.declaredMethod("twice").head
    val p = Symbol.newVal(Symbol.spliceOwner, "p", cls.typeRef, Flags.EmptyFlags, Symbol.noSymbol)
    val up = '{ Seven: Num }.asTerm.select(n)
    val base = Ref(p).select(TypeRepr.of[Num].typeSymbol.declaredMethod("n").head)
    val owners = List(Ref(p).select(n), up, base).map(t => t.symbol.owner.name + " " + t.tpe.widen.show)
    val values = '{ List(${ Ref(p).select(n).asExprOf[Int] }, ${ Ref(p).select(twice).asExprOf[Int] },
      ${ up.asExprOf[Int] }, ${ base.asExprOf[Int] }).mkString(" ") + ${ Expr(owners.mkString(" | ", ", ", "")) } }
    val instance = Apply(Select(New(TypeIdent(cls)), cls.primaryConstructor), Nil)
    Block(List(clsDef, ValDef(p, Some(instance))), values.asTerm).asExprOf[String]
  }

  /** A subclass of `Num` with `n` 5 and `twice`, twice the `n` of its `this`. */
  private def made(using Quotes)(name: String): (quotes.reflect.Symbol, quotes.reflect.ClassDef) = {
    import quotes.reflect.*
    val parents = List(TypeTree.of[Object], TypeTree.of[Num])
    def decls(cls: Symbol) = List("n", "twice").map(Symbol.newMethod(cls, _, ByNameType(TypeRepr.of[Int])))
    val cls = Symbol.newClass(Symbol.spliceOwner, name, parents.map(_.tpe), decls, None)
    val n = cls.declaredMethod("n").head
    val body = List(
      DefDef(n, _ => Some('{ 5 }.asTerm)),
      DefDef(cls.declaredMethod("twice").head, _ => Some('{ ${ This(cls).select(n).asExprOf[Int] } * 2 }.asTerm))
    )
    (cls, ClassDef(cls, parents, body))
  }
}

trait Narrow { def f(x: Int): String; def r: Any }

@experimental
object Overloads {
  /** `f(1)` and `r` of `Narrow`, then those of a class made as a subclass of it, selected on `x`. */
  inline def of(inline x: Any): String = ${ impl('x) }

  def impl(x: Expr[Any])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    def receiver(t: Term): Term = t match {
      case Inlined(_, Nil, u) => receiver(u)
      case _ => t
    }
    val narrow = TypeRepr.of[Narrow]
    val members = List("f", "r").map(narrow.typeSymbol.declaredMethod(_).head)
    def decls(cls: Symbol) = members.map(m => Symbol.newMethod(cls, m.name, narrow.memberType(m)))
    val cls = Symbol.newClass(Symbol.spliceOwner, "Unused", List(TypeRepr.of[Object], narrow), decls, None)
    val shown = (members ::: List("f", "r").map(cls.declaredMethod(_).head)).map { m =>
      val s = receiver(x.asTerm).select(m)
      val value = if (m.name == "f") s.appliedTo(Literal(IntConstant(1))) else s
      '{ ${ Expr(s.symbol.owner.name + ".") } + ${ value.asExpr } }
    }
    '{ ${ Expr.ofList(shown) }.mkString(" ") }
  }
}
