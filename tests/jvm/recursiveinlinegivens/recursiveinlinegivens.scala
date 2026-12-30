// Inline givens that need themselves by name: the reference to the given survives their expansion.
import scala.compiletime.*

trait Countdown[A] { def from(n: Int): String }
object Countdown {
  inline given next: [A] => (self: => Countdown[A]) => Countdown[A] = {
    val label = summonInline[Label[A]].text
    new Countdown[A] { def from(n: Int) = if (n == 0) label else s"$n " + self.from(n - 1) }
  }
}

trait Label[A] { def text: String }
object Label {
  given Label[Int] = new Label[Int] { def text = "int" }
  given Label[String] = new Label[String] { def text = "string" }
}

trait Early[A] { def from(n: Int): String }
object Early {
  transparent inline given next: [A] => (self: => Early[A]) => Early[A] =
    new Early[A] { def from(n: Int) = if (n == 0) "end" else s"$n " + self.from(n - 1) }
}

trait Shape[A] { def show(n: Int): String }
object Shape {
  inline given int: Shape[Int] = new Shape[Int] { def show(n: Int) = "int" }
  inline given pair: [A, B] => (a: => Shape[A], b: => Shape[B], both: => Shape[(A, B)]) => Shape[(A, B)] = {
    val first = () => a.show(0)
    new Shape[(A, B)] {
      def show(n: Int) = if (n == 0) "." else s"(${first()}, ${b.show(n - 1)}) " + both.show(n - 1)
    }
  }
}

trait Loop[A] { def go(n: Int): String }
object Loop extends LowLoop {
  transparent inline given again: [A] => Loop[A] =
    new Loop[A] { def go(n: Int) = if (n == 0) "." else "again " + summonInline[Loop[A]].go(n - 1) }
}
trait LowLoop { given low: [A] => Loop[A] = new Loop[A] { def go(n: Int) = "low" } }

trait Late[A] { def go(n: Int): String }
object Late extends LowLate {
  inline given again: [A] => Late[A] =
    new Late[A] { def go(n: Int) = if (n == 0) "." else "again " + summonInline[Late[A]].go(n - 1) }
}
trait LowLate { given low: [A] => Late[A] = new Late[A] { def go(n: Int) = "low" } }

trait Start[A] { def go(n: Int): String }
object Start {
  given loop: [A] => (l: => Loop[A]) => Start[A] = new Start[A] { def go(n: Int) = "loop " + l.go(n) }
}
trait StartLate[A] { def go(n: Int): String }
object StartLate {
  given late: [A] => (l: => Late[A]) => StartLate[A] =
    new StartLate[A] { def go(n: Int) = "late " + l.go(n) }
}

inline def summoned[A]: String = summonInline[Countdown[A]].from(2)
inline def matched[A]: String = summonFrom { case c: Countdown[A] => c.from(2); case _ => "none" }
inline def started[A]: String = summonInline[Start[A]].go(2)
inline def startedLate[A]: String = summonFrom { case s: StartLate[A] => s.go(2) }
inline def shown[A]: String = List(2).map(n => summonInline[Shape[A]].show(n)).head

@main def recursiveinlinegivensMain(): Unit = {
  println(summoned[Int])
  println(matched[String])
  println(summon[Early[Int]].from(2))
  println(shown[(Int, (Int, Int))])
  println(started[Int])
  println(startedLate[Int])
}
