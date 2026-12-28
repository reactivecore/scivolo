import scala.compiletime.testing.{Error, typeCheckErrors}
import scala.compiletime.{constValue, constValueTuple, erasedValue, error, requireConst, summonFrom, summonInline}
import scala.deriving.Mirror

trait Names[A]
object Names {
  inline def check[T <: Tuple]: Unit = inline erasedValue[T] match {
    case _: EmptyTuple => ()
    case _: (h *: t) =>
      inline summonInline[Mirror.Of[h]] match {
        case m: Mirror.ProductOf[`h`] =>
          inline erasedValue[m.MirroredElemTypes] match {
            case _: EmptyTuple => ()
            case _ => error("non singleton case")
          }
      }
      check[t]
  }
  inline def derived[A](using m: Mirror.SumOf[A]): Names[A] = {
    check[m.MirroredElemTypes]
    new Names[A] {}
  }
}

trait Missing[A]
object Missing { given Missing[Int] = new Missing[Int] {} }
class Impl[A](a: A) extends Missing[A]

object Calls {
  def flag: Boolean = true
  def pair(a: Any, b: Any): Any = a
  def lists(a: Any)(b: Any): Any = a

  inline def one: Unit = error("one")
  inline def other: Unit = error("other")
  inline def two: Unit = { error("first"); error("second") }
  inline def nested: Unit = { one; other }
  transparent inline def clear: Any = { one; other }
  inline def viaClear: Unit = { clear; other }
  inline def loop(n: Int): Unit = inline if n == 0 then () else { error("step"); loop(n - 1) }
  inline def inBranches(b: Boolean): Unit = if b then one else other
  inline def inCases(x: Int): Unit = x match { case 1 => one; case _ => other }
  inline def tried: Unit = try one catch { case _: Exception => other }
  inline def inMembers: AnyRef = new Object { def a: Unit = one; def b: Unit = other }
  inline def param(inline x: Any): Unit = { one; x }
  inline def byValue(x: Any): Unit = { other; println(x) }

  inline def summonThenError: Unit = { summonInline[Missing[String]]; error("after") }
  inline def errorThenSummon: Unit = { error("before"); summonInline[Missing[String]]; () }
  inline def twoSummons: Unit = { summonInline[Missing[String]]; summonInline[Missing[Long]]; () }
  inline def errorThenConst[T]: Unit = { one; println(constValue[T]) }
  inline def errorThenFound: Unit = { one; println(summonInline[Missing[Int]]) }
  inline def errorThenRequire(x: Int): Unit = { one; requireConst(x) }
  inline def errorThenMatch[T]: Unit = { one; inline erasedValue[T] match { case _: String => other } }
  inline def summonMatch[A]: Unit = { one; inline summonInline[Missing[A]] match { case _: Missing[Int] => () } }
  inline def fromOther: Unit = summonFrom { case _: Missing[Int] => other; case _ => one }
  inline def errorThenIf: Unit = { one; inline if Calls.flag then other else one }
  inline def errorThenTrueIf: Unit = { one; inline if true then other else one }

  inline def inArgs: Unit = println(pair(one, other))
  inline def argsAfter: Unit = { one; println(pair(other, one)) }
  inline def argThenCall: Unit = { println(one); other }
  inline def inLists: Unit = { lists(one)(other); () }
  inline def created: Any = { new Impl(one); new Impl(other) }
  inline def inLambdas: Any = { val f = (x: Int) => one; pair(f, (y: Int) => other) }
  inline def named: Unit = println(pair(b = one, a = other))
  inline def interpolated: String = s"${one} ${other}"
}

object severalinlineerrors {
  def show(errors: List[Error]): Unit =
    println(errors.map(e => s"${e.message.linesIterator.next()}|${e.column}"))

  def main(args: Array[String]): Unit = {
    println(typeCheckErrors("enum E derives Names { case A(i: Int); case B(i: Int) }").map(_.message))
    println(typeCheckErrors("enum E derives Names { case A; case B }").map(_.message))
    show(typeCheckErrors("Calls.two"))
    show(typeCheckErrors("Calls.nested"))
    show(typeCheckErrors("Calls.one; Calls.other"))
    show(typeCheckErrors("Calls.two\nCalls.nested"))
    show(typeCheckErrors("Calls.clear"))
    show(typeCheckErrors("Calls.viaClear"))
    show(typeCheckErrors("Calls.loop(3)"))
    show(typeCheckErrors("Calls.inBranches(args.isEmpty)"))
    show(typeCheckErrors("Calls.inCases(args.length)"))
    show(typeCheckErrors("Calls.tried"))
    show(typeCheckErrors("Calls.inMembers"))
    show(typeCheckErrors("Calls.param(Calls.other)"))
    show(typeCheckErrors("Calls.byValue(Calls.one)"))

    show(typeCheckErrors("Calls.summonThenError"))
    show(typeCheckErrors("Calls.errorThenSummon"))
    show(typeCheckErrors("Calls.twoSummons"))
    show(typeCheckErrors("Calls.errorThenConst[Int]"))
    show(typeCheckErrors("Calls.errorThenFound"))
    show(typeCheckErrors("Calls.errorThenRequire(args.length)"))
    show(typeCheckErrors("Calls.errorThenMatch[String]"))
    show(typeCheckErrors("Calls.summonMatch[Int]"))
    show(typeCheckErrors("Calls.fromOther"))
    show(typeCheckErrors("Calls.errorThenIf"))
    show(typeCheckErrors("Calls.errorThenTrueIf"))

    show(typeCheckErrors("Calls.inArgs"))
    show(typeCheckErrors("Calls.one; Calls.inArgs"))
    show(typeCheckErrors("Calls.one; Calls.other; Calls.inArgs"))
    show(typeCheckErrors("Calls.pair(Calls.one, Calls.other)"))
    show(typeCheckErrors("Calls.argsAfter"))
    show(typeCheckErrors("Calls.argThenCall"))
    show(typeCheckErrors("Calls.inLists"))
    show(typeCheckErrors("Calls.created"))
    show(typeCheckErrors("Calls.inLambdas"))
    show(typeCheckErrors("Calls.named"))
    show(typeCheckErrors("Calls.interpolated"))

    show(typeCheckErrors("constValue[Int]"))
    show(typeCheckErrors("constValueTuple[(1, Int, String)]"))
  }
}
