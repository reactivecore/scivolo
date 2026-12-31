// Calls with named arguments in another order whose dependent result is a further parameter clause.

abstract class Source { type T; def value: T }
val one: Source { type T = Int } = new Source { type T = Int; def value = 1 }
def two: Source { type T = Int } = { println("two"); new Source { type T = Int; def value = 2 } }
def count: Int = { println("count"); 9 }

def sorted(i: Int, s: Source)(using Ordering[Int]): s.T = s.value
def repeated(i: Int, s: Source, xs: Int*)(using Ordering[Int]): s.T = s.value
def curried(i: Int, s: Source)(x: s.T): s.T = x
def paired[A](i: A, s: Source)(using o: Ordering[A]): (s.T, A) = (s.value, i)
def proven(i: Int, s: Source)(using e: s.T =:= Int): Int = e(s.value) + i

@main def reordereddependents(): Unit = {
  println(sorted(s = one, i = count) + 1)
  println(repeated(s = one, i = count) + 1)
  println(curried(s = one, i = count)(4) + 1)
  println(paired(s = one, i = count)._1 + 1)
  println(proven(s = one, i = count))
  println(sorted(s = two, i = count))
}
