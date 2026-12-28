trait Named[T] { def name: String }
object Named {
  def of[T](n: String): Named[T] = new Named[T] { def name = n }
  given int: Named[Int] = of("Int")
  given any: Named[Any] = of("Any")
  given chars: Named[CharSequence] = of("CharSequence")
  given string: Named[String] = of("String")
  given pair: [A, B] => (a: Named[A], b: Named[B]) => Named[(A, B)] = of(s"(${a.name}, ${b.name})")
}

def below[A, B <: A](a: A, b: B): (A, B) = (a, b)
def above[B, A >: B](a: A, b: B): (A, B) = (a, b)
def bounded[A <: CharSequence, B <: A](a: A, b: B): (A, B) = (a, b)
def chain[A, B <: A, C <: B](a: A, b: B, c: C): (A, (B, C)) = (a, (b, c))
def fork[A, B <: A, C <: A](a: A, b: B, c: C): (A, (B, C)) = (a, (b, c))
def function[A, R](f: A => R)(using r: Named[R]): String = r.name

object boundedcallees {
  def main(args: Array[String]): Unit = {
    println(function(below(_, 5)))
    println(function(below(5, _)))
    println(function(above(_, 5)))
    println(function(bounded(_, "a")))
    println(function(chain(_, 5, 6)))
    println(function(chain(5, _, 6)))
    println(function(fork(_, 5, "a")))
    println(function(x => below(x, 5)))
    println(function((x: Int) => below(x, 5)))
  }
}
