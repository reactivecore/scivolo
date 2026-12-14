package lib

import java.time.{Duration, Instant, ZoneOffset}
import scala.quoted.*

class Box[T](val x: T):
  override def toString = s"Box($x)"

class Two[T](val x: T)(val y: T):
  override def toString = s"Two($x, $y)"

/** Macro implementations naming JDK classes Scala Native's javalib lacks (`java.time.Duration`). */
object Macros:
  inline def isDuration[T]: Boolean = ${ isDurationImpl[T] }
  def isDurationImpl[T: Type](using Quotes): Expr[Boolean] =
    import quotes.reflect.*
    Expr(TypeRepr.of[T] =:= TypeRepr.of[Duration])

  inline def kind[T]: String = ${ kindImpl[T] }
  def kindImpl[T: Type](using Quotes): Expr[String] =
    Type.of[T] match
      case '[Instant]        => Expr("instant")
      case '[Option[Duration]] => Expr("optional duration")
      case '[t]              => Expr(Type.show[t])

  inline def seconds(n: Long): Duration = ${ secondsImpl('n) }
  def secondsImpl(n: Expr[Long])(using Quotes): Expr[Duration] = '{ Duration.ofSeconds($n) }

  val offsets: Array[ZoneOffset] = new Array(4)
  val strings: Array[String] = new Array(3)
  inline def lengths: Int = ${ lengthsImpl }
  def lengthsImpl(using Quotes): Expr[Int] = Expr(offsets.length * 10 + strings.length)

  inline def array[T](n: Int): Array[T] = ${ arrayImpl[T]('n) }
  def arrayImpl[T: Type](n: Expr[Int])(using Quotes): Expr[Array[T]] =
    import quotes.reflect.*
    val constructor = Select(New(TypeIdent(defn.ArrayClass)), defn.ArrayClass.primaryConstructor)
    Apply(TypeApply(constructor, List(TypeTree.of[T])), List(n.asTerm)).asExprOf[Array[T]]

  inline def constructed[T]: String = ${ constructedImpl[T] }
  def constructedImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    def result(t: TypeRepr): String = t match
      case PolyType(_, _, r)   => result(r)
      case MethodType(_, _, r) => result(r)
      case r                   => r.typeSymbol.fullName
    val children = TypeRepr.of[T].typeSymbol.children
    Expr(children.map(c => result(c.typeRef.memberType(c.primaryConstructor))).mkString(" "))

  inline def signature[T]: String = ${ signatureImpl[T] }
  def signatureImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val t = TypeRepr.of[T]
    val constructor = t.typeSymbol.primaryConstructor
    def shown(signature: TypeRepr): String = signature match
      case p: PolyType              => shown(p.appliedTo(t.typeArgs))
      case MethodType(_, params, r) => params.map(_.show).mkString("(", ", ", ")") + shown(r)
      case r                        => r.show
    val ref = t.select(constructor)
    val created = Select(New(TypeTree.of[T]), constructor).tpe
    val signatures = List(t.memberType(constructor), ref.widen, ref.widenTermRefByName, created.widen)
    Expr(signatures.map(shown).distinct.mkString(" "))

  inline def made[T](x: T): String = ${ madeImpl[T]('x) }
  def madeImpl[T: Type](x: Expr[T])(using Quotes): Expr[String] =
    import quotes.reflect.*
    def made(name: String, args: List[Term]*) =
      val c = Symbol.requiredClass(name)
      val constructor = Select(New(TypeIdent(c)), c.primaryConstructor)
      args.foldLeft[Term](TypeApply(constructor, List(TypeTree.of[T])))(Apply(_, _))
    val (box, two) = (made("lib.Box", List(x.asTerm)), made("lib.Two", List(x.asTerm), List(x.asTerm)))
    val shown = List(box, two).map(_.tpe.show).mkString(" ", " ", "")
    '{ "" + ${ box.asExpr } + ${ two.asExpr } + ${ Expr(shown) } }
