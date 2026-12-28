import failingcandidates.*

import scala.compiletime.*
import scala.util.NotGiven

trait Wrap[R] { def name: String }
object Wrap extends WrapLow {
  given no: [R] => NotGiven[ByMacro[R]] => Wrap[R] = new Wrap[R] { def name = "without" }
}
trait WrapLow {
  given yes: [R] => (m: ByMacro[R]) => Wrap[R] = new Wrap[R] { def name = "with " + m.name }
}

trait Two[R] { def name: String }
object Two {
  inline given first: [R] => (m: ByError[R]) => Two[R] = new Two[R] { def name = "first" }
  given second: Two[Int] = new Two[Int] { def name = "second" }
}

trait Later[A] { def name: String }
object Later {
  given pair: [A] => (y: Asks[A], p: Only[A]) => Later[String] =
    new Later[String] { def name = y.name + p.name }
}
trait Asks[A] { def name: String }
object Asks {
  inline given asks: [A] => Asks[A] = new Asks[A] { def name = "asks " + summonInline[Only[A]].name }
}
trait Only[A] { def name: String }
object Only { given Only[Int] = new Only[Int] { def name = "only" } }

trait Known[T] { def name: String }
object Known extends KnownLow {
  inline given known: [T] => Known[T] =
    inline if constValueOpt[T].isDefined then new Known[T] { def name = "constant" }
    else new Known[T] { def name = "variable" }
}
trait KnownLow { given low: [T] => Known[T] = new Known[T] { def name = "low" } }

trait Value[T] { def name: String }
object Value {
  inline given value: [T] => Value[T] = inline constValueOpt[T] match {
    case Some(v) => new Value[T] { def name = "value " + v }
    case None    => new Value[T] { def name = "no value" }
  }
}

inline def byMacro[R]: String = summonFrom {
  case _: NotGiven[ByMacro[R]] => "not given"
  case _                       => "given"
}
inline def byError[R]: String = summonFrom {
  case _: NotGiven[ByError[R]] => "not given"
  case _                       => "given"
}
inline def twice[R]: String = summonFrom {
  case _: NotGiven[NotGiven[ByMacro[R]]] => "given"
  case _                                 => "not given"
}
inline def wrap[R]: String = summonInline[Wrap[R]].name
inline def two[R]: String = summonFrom { case t: Two[R] => t.name; case _ => "none" }
inline def known[T]: String = summonFrom { case k: Known[T] => k.name; case _ => "none" }
inline def value[T]: String = summonFrom { case v: Value[T] => v.name; case _ => "none" }
inline def later: String = summonFrom { case l: Later[String] => l.name; case _ => "none" }

@main def failingcandidatesMain(): Unit = {
  println(byMacro[Int] + ", " + byMacro[String])
  println(byError[Int] + ", " + byError[String])
  println(twice[Int] + ", " + twice[String])
  println(summonInlineNot[Int])
  println(wrap[Int] + ", " + wrap[String])
  println(two[Int] + ", " + two[String])
  println(later)
  println(known[Int] + ", " + value[Int] + ", " + value[3])
}
inline def summonInlineNot[R]: Boolean = summonInline[NotGiven[ByError[R]]] != null
