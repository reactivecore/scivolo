package legacy

import scala.quoted.*

object Legacy:
  inline def kind[T]: String = ${ kindImpl[T] }
  def kindImpl[T: Type](using Quotes): Expr[String] =
    Type.of[T] match
      case '[List[t]] => Expr("list of " + Type.show[t])
      case '[t] => Expr("other " + Type.show[t])

  inline def fields[T]: Int = ${ fieldsImpl[T] }
  def fieldsImpl[T: Type](using Quotes): Expr[Int] = Fields(quotes).count[T]

  inline def members[A]: String = ${ membersImpl[A] }
  def membersImpl[A: Type](using q: Quotes): Expr[String] =
    val helper = new Helper[A]:
      val quotes: Quotes = q
      val aTpe: Type[A] = Type.of[A]
    helper.describe

  inline def converted[T]: String = ${ convertedImpl[T] }
  def convertedImpl[T: Type](using Quotes): Expr[String] =
    Expr.summon[Conversion[T, ? <: Product]] match
      case Some('{ $c: Conversion[T, Boxed[p]] }) => Expr("to " + Type.show[p])
      case _ => Expr("none")

  inline def caught: String = ${ caughtImpl }
  def caughtImpl(using Quotes): Expr[String] =
    try Expr(Unread.size.toString)
    catch case _: Throwable => Expr("caught")

  inline def refusedFile: Int = ${ refusedFileImpl }
  def refusedFileImpl(using Quotes): Expr[Int] = Expr(Refused.r.hashCode)

  inline def preferred[A]: String = ${ preferredImpl[A] }
  def preferredImpl[A: Type](using q: Quotes): Expr[String] = Preferring[A](q, Type.of[A]).describe

  inline def escaping[A]: String = ${ escapingImpl[A] }
  def escapingImpl[A: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val fields = List(TypeRepr.of[A], TypeRepr.of[Int]).zipWithIndex.map { case (r, i) =>
      r.asType match
        case '[t] =>
          val default: Option[Expr[t]] = None
          Escaped(i, r.show, default)
    }
    Expr(fields.map(f => s"${f.i}:${f.shown}").mkString(","))

  inline def optional[A]: String = ${ optionalImpl[A] }
  def optionalImpl[A: Type](using q: Quotes): Expr[String] = Optionals(q).describe[A]

  inline def spliced: String = ${ splicedImpl }
  def splicedImpl(using Quotes): Expr[String] =
    val word = "spliced"
    '{ ${ Expr(word) } + "!" }

  inline def fromScalaFile: Boolean = ${ fromScalaFileImpl }
  def fromScalaFileImpl(using q: Quotes): Expr[Boolean] =
    Expr(q.reflect.Position.ofMacroExpansion.sourceFile.toString.endsWith(".scala"))

  inline def bundled: String = ${ bundledImpl }
  def bundledImpl(using Quotes): Expr[String] =
    Expr(java.util.ResourceBundle.getBundle("legacy.Messages").getString("greeting"))

  inline def canonical: String = ${ canonicalImpl }
  def canonicalImpl(using Quotes): Expr[String] =
    Expr(Some(1).getClass.getCanonicalName + " " + None.getClass.getCanonicalName)

  inline def marked: Boolean = ${ markedImpl }
  def markedImpl(using Quotes): Expr[Boolean] =
    val none: Option[Marker] = None
    Expr(none.isEmpty)

  inline def counted: Int = ${ countedImpl }
  def countedImpl(using Quotes): Expr[Int] =
    val once = new Iterator[Int]:
      private var spent = false
      def hasNext: Boolean = !spent
      def next(): Int = { spent = true; 7 }
    Expr(once.sum)

  inline def greeted: String = ${ greetedImpl }
  def greetedImpl(using Quotes): Expr[String] =
    val greeter: Greeter = name => "hi " + name
    Expr(greeter.greet("java"))

  inline def defaulted: String = ${ defaultedImpl }
  def defaultedImpl(using Quotes): Expr[String] =
    val d: Defaulted = new Defaulted {}
    Expr(d.name())

  inline def counted3: Int = ${ counted3Impl }
  def counted3Impl(using Quotes): Expr[Int] = Expr(new Counted().count())

  inline def mapped: Int = ${ mappedImpl }
  def mappedImpl(using Quotes): Expr[Int] =
    val twice: Mapper[Integer] = x => x * 2
    Expr(twice.map(4).intValue)

  inline def spanned: String = ${ spannedImpl }
  def spannedImpl(using Quotes): Expr[String] = Expr(new Spanned(5).text)

  def lined: Int = Here.line

  inline def reached: Int = ${ reachedImpl }
  def reachedImpl(using Quotes): Expr[Int] = Expr(lined)

  inline def held: Int = ${ heldImpl }
  def heldImpl(using Quotes): Expr[Int] = Expr(Holder.n)

  inline def contexts: String = ${ contextsImpl }
  def contextsImpl(using Quotes): Expr[String] = Expr(Contexts.all + " " + Contexts.listed[Int])

  inline def failed: String = ${ failedImpl }
  def failedImpl(using Quotes): Expr[String] =
    def access(x: => Int): String =
      try x.toString
      catch case e: Throwable => e.getClass.getName
    Expr(List(access(Boom.x), access(Boom.x), access(Asserted.x), access(Asserted.x)).mkString(" "))

  inline def stubbed: String = ${ stubbedImpl }
  def stubbedImpl(using Quotes): Expr[String] =
    val plain = Stubbing.plain
    val x =
      try Stubbed.x.toString
      catch case e: Throwable => e.getClass.getName
    Expr(s"$plain $x")

  inline def measured: Int = ${ measuredImpl }
  def measuredImpl(using Quotes): Expr[Int] =
    Expr(new Measured(new Shapes.Sized { type T = Int; def size = 3 }).n)

  inline def joint: Int = ${ jointImpl }
  def jointImpl(using Quotes): Expr[Int] =
    val p: Named & Shown = new Named with Shown { def name: String = "abc" }
    Expr(p.name.length)

  inline def usings[T]: Int = ${ usingsImpl[T] }
  def usingsImpl[T: Type](using Quotes): Expr[Int] = new Collect[T].shown

  private class Collect[T: Type](using val quotes: Quotes):
    def shown: Expr[Int] = Expr(Type.show[T].length)

final class Spanned private (n: Long, unit: String):
  def this(n: Long) = this(n, " ms")
  def text: String = s"$n$unit"

final class Located(val line: Int)

trait LocatedMacro:
  import scala.language.experimental.macros
  inline implicit def generate: Located = new Located(42)
  implicit def generate: Located = macro ???

object Located extends LocatedMacro

trait Named { def name: String }
trait Shown { def name: Any }

case class Escaped[T](i: Int, shown: String, default: Option[Expr[T]])

trait SelfTyped { self: OptionSide =>
  type Q <: Quotes
  protected val quotes: Q

  import quotes.reflect.*

  private given q: Q = quotes

  protected object OptionArg:
    def unapply(tpr: TypeRepr): Option[TypeRepr] =
      if self.isOptional(tpr) then
        tpr match
          case AppliedType(_, args) => args.headOption
          case _ => None
      else None
}

trait OptionSide:
  type Q <: Quotes
  protected val quotes: Q

  import quotes.reflect.*

  private given q: Q = quotes

  protected final def isOptional(tpr: TypeRepr): Boolean = tpr <:< TypeRepr.of[Option[?]]

class Optionals(q0: Quotes) extends SelfTyped with OptionSide:
  type Q = Quotes
  protected val quotes: Q = q0

  import quotes.reflect.*

  def describe[A: Type]: Expr[String] =
    given Quotes = quotes
    TypeRepr.of[A] match
      case OptionArg(arg) => Expr("option of " + arg.show)
      case _ => Expr("plain")

trait Based[A]:
  def q: Quotes
  protected implicit lazy val baseTpe: Type[A] =
    given Quotes = q
    Type.of[Int].asInstanceOf[Type[A]]

class Preferring[A](val q: Quotes, own: Type[A]) extends Based[A]:
  protected given ownTpe: Type[A] = own
  def describe: Expr[String] =
    given Quotes = q
    Expr(Type.show[List[A]])

type Boxed[U <: Product] = U

class Fields(val q: Quotes):
  private case class Field[A](name: String, default: Option[A])
  def count[T: Type]: Expr[Int] =
    given Quotes = q
    import q.reflect.*
    Expr(TypeRepr.of[T].typeSymbol.caseFields.map(s => Field[Int](s.name, None)).size)

trait Tagged[A]:
  val quotes: Quotes
  protected implicit val aTpe: Type[A]

trait Helper[A] extends Tagged[A]:
  given Quotes = quotes
  import quotes.reflect.*

  private class Counter extends TreeAccumulator[Int]:
    def foldTree(n: Int, tree: Tree)(owner: Symbol): Int = n + 1

  private case class Holder[T](name: String)

  def describe: Expr[String] =
    type Sub[U <: A] = U
    type Opts = A
    val opts = Type.show[Opts]
    val held = List(TypeRepr.of[A]).map { r =>
      r.asType match
        case '[Sub[s]] => Holder[s](Type.show[s])
        case _ => Holder[A]("other")
    }
    val counted = Counter().foldTree(0, Literal(IntConstant(1)))(Symbol.spliceOwner)
    Expr(s"$opts ${held.map(_.name).mkString} $counted")

object Unread:
  def size: Int =
    val h: java.lang.invoke.MethodHandle = null
    if h == null then 1 else (h.invokeExact(): Int)

object Boom:
  val x: Int = throw new RuntimeException("boom")

object Asserted:
  val x: Int = throw new AssertionError("asserted")

object Refused:
  val r: Object = null
  val h: java.lang.invoke.MethodHandle = null
  if h != null then (h.invokeExact(): Unit)

object Owners:
  def siblings(rs: List[Type[?]])(using Quotes): Int =
    val a = rs.map { r => r match { case '[t] => Escaped(0, "", Option.empty[Expr[t]]) } }
    val b = rs.map { r => r match { case '[t] => Escaped(1, "", Option.empty[Expr[t]]) } }
    a.size + b.size

  def nested(rs: List[Type[?]])(using Quotes): Int =
    val a = rs.map { r =>
      r match
        case '[u] =>
          val inner = rs.map { s => s match { case '[t] => Escaped(0, "", Option.empty[Expr[(u, t)]]) } }
          inner.size
    }
    a.sum

  def inLocalDef(rs: List[Type[?]])(using Quotes): Int =
    def go(): Int =
      val a = rs.map { r => r match { case '[t] => Escaped(0, "", Option.empty[Expr[t]]) } }
      a.size
    go()

object Functions:
  inline def parameter(inline f: Any): String = ${ parameterImpl('f) }

  def parameterImpl(f: Expr[Any])(using Quotes): Expr[String] = f match
    case '{ $g: (a => b) } => Expr(Type.show[a])
    case _                 => Expr("no function")
