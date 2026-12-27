import implicitmacros.*
import scala.compiletime.{summonFrom, summonInline}
import scala.compiletime.testing.{typeCheckErrors, typeChecks}
import scala.util.NotGiven

class Wrapped[T](val text: String)

trait LowWrapped {
  given low[T]: Wrapped[T] = Wrapped("low")
}

object Wrapped extends LowWrapped {
  given only[T](using o: Only[T]): Wrapped[T] = Wrapped(o.text)
}

class Shown[T](val text: String)

object Shown {
  given shown[T](using s: Show[T]): Shown[T] = Shown(s.text)
}

class Mixing extends Mixed

class Deriving extends Based

object ImplicitMacros {
  /** The macro `Show.materialize` ranks above the inherited `fallback` and fails. */
  def fallback: String = implicitly[Show[Int]].text + " " + summon[Shown[Int]].text

  /** The macro `Only.materialize` fails the nested search of `Wrapped.only`. */
  def nested: String = summon[Wrapped[Int]].text

  def views: String = {
    import implicitmacros.PlainViews.plainMeters
    import implicitmacros.Views.{toFunction, toMeters}
    val m: Meters = 3
    s"${m.n} ${4.n}"
  }

  def explicitAndDefault: String = {
    def f(using o: Only[Int] = Only("default")): String = o.text
    given a: Only[String] = Only("given")
    f + " " + summon[Only[String]].text
  }

  inline def inlined: String = summonFrom {
    case o: Only[Int] => o.text
    case _ => summonInline[Show[Int]].text
  }

  def main(args: Array[String]): Unit = {
    println(new Nat(4).twice)
    println(Calls.pick(1))
    println(fallback)
    println(nested)
    println(views)
    println(explicitAndDefault)
    println(inlined)
    println(summon[NotGiven[Only[Int]]] != null)
    println(s"${new Mixing().plain} ${new Deriving().plain}")
    println(typeChecks("Calls.one"))
    println(typeChecks("Calls.function(1)"))
    println(typeChecks("summon[Only[Int]]"))
    println(typeChecks("summon[Needy[Int]]"))
    println(summon[NotGiven[Needy[Int]]] != null)
    println(typeChecks("1 match { case Extract(i) => i }"))
    println(typeCheckErrors("Calls.one").map(_.message))
  }
}
