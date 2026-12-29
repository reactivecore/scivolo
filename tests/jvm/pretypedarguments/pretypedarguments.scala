import scala.collection.immutable.{BitSet, SortedMap}

class Methods:
  def text(x: Int): String = s"t$x"
  def over(x: Int): Int = x + 1
  def over(x: String): String = x

def swap[A, B](pair: (A, B)): (B, A) = pair.swap
def swapAt[A, B](n: Int)(pair: (A, B)): (B, A) = pair.swap
def same[A](n: Int)(x: A): A = x
def minus(n: Int)(x: Int): Int = n - x
def constant[A](x: A): Int = 4

def one(f: Int => Int): String = s"int ${f(1)}"
def one(f: Int => String)(using DummyImplicit): String = s"string ${f(1)}"

def two(f: String => Int, g: Int => Int): String = s"int ${g(f("xx"))}"
def two(f: String => Int, g: Int => String)(using DummyImplicit): String = s"string ${g(f("xx"))}"

def last(f: Int => Int, x: String): String = s"$x ${f(1)}"
def last(f: Int => Int, x: Int): String = s"${x + 1} ${f(1)}"

@main def pretypedarguments =
  val yes = BitSet(1).nonEmpty
  val methods = Methods()
  println(Map(1 -> 2).map(if yes then swap else identity))
  println(Map(1 -> 2).map(f = if yes then swap else identity))
  println(Map(1 -> 2).map(try identity finally println("finally")))
  println(BitSet(1, 2).map(same(2)))
  println(BitSet(1, 2).map(minus(5)))
  println(SortedMap(3 -> 1).map(swapAt(5)))
  println(one(if yes then methods.over else methods.over))
  println(one { println("block"); methods.text })
  println(two(_.length, if yes then same(1) else same(2)))
  println(two(constant, methods.text))
  println(last(f = same(2), x = 2))
  println(Map(1 -> 2, 3 -> 4).collect { println("block"); { case (1, n) => n } })
  println("ab".map { println("block"); c => c.toUpper })
