// Functions against single abstract method types behind aliases between refinements, refined by
// types and terms, and intersected with a parent.

trait Step { type Q; type P; def k: Int = 5; def go(a: Int): Int }
type Numbered = Step { type Q = Int }
type Named = Numbered { type P = String }

trait Special extends Step
trait Other

trait Sized[A] { type Q; def of(a: A): Q }
type Result[A, R] = Sized[A] { type Q = R }
type Count[A] = Result[A, Int]

def next(i: Int): Int = i + 1

def run(s: Named): Int = s.go(1)
def both(s: Step & Special): Int = s.go(2)
def choose(s: Step & Special): String = "function"
def choose(s: Any): String = "any"

@main def aliasedsams(): Unit = {
  val named: Named = i => i + 1
  println(named.go(1))
  println(run(next))
  println(run(_ + 3))

  val mixed: Step { def k: Int; type Q = Int } = i => i + 4
  println(mixed.go(1) + mixed.k)

  println(both(i => i * 3))
  println(both(next))
  println(choose((i: Int) => i))

  val count: Count[String] { type Q = Int } = _.length
  println(count.of("abc"))
}
