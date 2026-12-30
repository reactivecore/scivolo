type Row = (a: Int, b: String)

object Over:
  def named(f: Row => Int): String = "row"
  def named(f: String): String = "string"
  def arity(f: Row => Int): String = "one"
  def arity(f: (Row, Row, Row) => Int): String = "three"
  def chain(f: (Int *: String *: EmptyTuple) => Int): String = "chain"
  def chain(f: String): String = "string"
  def plain(f: ((Int, String)) => Int): String = "tuple"
  def plain(f: String): String = "string"
  def bound[T <: (Int, String)](f: T => Int): String = "bound"
  def bound(f: String): String = "string"
  def namedBound[T <: Row](f: T => Int): String = "named bound"
  def namedBound(f: String): String = "string"

def lazily(f: (=> Row) => Int): Int = f((a = 5, b = "l"))
def context(f: ((Int, String)) ?=> Int): Int = f(using (6, "c"))
def namedContext(f: Row ?=> Int): Int = f(using (a = 7, b = "n"))

trait Fun:
  def run(r: Row): Int

class Members:
  def partial(f: PartialFunction[Row, Int]): String = s"member ${f((a = 1, b = "p"))}"
  def sam(f: Fun): String = s"member ${f.run((a = 2, b = "s"))}"
  def chain(f: PartialFunction[Int *: String *: EmptyTuple, Int]): String = s"member ${f((3, "c"))}"

implicit class Converted(m: Members):
  def partial(f: (Int, String) => Int): String = "conversion"
  def sam(f: (Int, String) => Int): String = "conversion"
  def chain(f: (Int, String) => Int): String = "conversion"

def sam(f: Fun): Int = f.run((a = 7, b = "s"))
def bounded[T <: (a: Int, b: String)](l: List[T]): List[String] = l.map((a, b) => s"$a$b")
def generic[A, B](l: List[(x: A, y: B)]): List[B] = l.map((x, y) => y)

def lists(rows: List[(a: Int, b: String)], aliased: List[Row]): Unit =
  println(rows.map((a, b) => s"$a $b").head)
  println(aliased.map((a, b) => s"$a $b").head)
  println(rows.filter((a, b) => a > 1).head)
  println(rows.flatMap((n, s) => List(s, n)).head)
  println(rows.withFilter((a, b) => a > 1).map((a, b) => b).head)
  println(rows.sortBy((a, b) => a).head)
  println(rows.map(_ -> _).head)
  println(rows.map((_, b) => b).last)
  println(rows.map { (a, b) => a }.sum)
  println(rows.partition((a, b) => a > 1)._2.head)
  rows.foreach((a, b) => println(s"$a $b"))
  println((for (x, y) <- rows if x > 1 yield y).head)

def others(rows: List[Row]): Unit =
  println(rows.toVector.map((a, b) => s"$a $b").last)
  println(rows.iterator.map((a, b) => s"$a $b").next())
  println(rows.toArray.map((a, b) => s"$a $b").length)
  println(Option((k = 1, v = 2)).map((k, v) => k + v).get)
  println(Map("k" -> (a = 1, b = "z")).values.map((a, b) => b * a).head)

def tuples(rows: List[(Int, String)]): Unit =
  println(rows.map((a, b) => s"$a $b").head)
  println(rows.map((a: Int, b) => s"$a $b").head)
  println(rows.map((a: Int, b: String) => s"$a $b").head)
  println(rows.toMap.map((a, b) => (b, a)).size)

@main def namedtuplelambdas =
  val rows = List((a = 42, b = "x"), (a = 1, b = "y"))
  lists(rows, rows)
  others(rows)
  tuples(List((42, "x"), (1, "y")))
  println(Over.named((a, b) => a))
  println(Over.arity((a, b) => a))
  println(Over.chain((a, b) => a))
  println(Over.plain((a: Int, b) => a))
  println(Over.bound((a, b) => a))
  println(Over.namedBound((a, b) => a))
  println(lazily((a, b) => a))
  println(context((a, b) ?=> a + summon[(Int, String)]._1))
  println(namedContext((a, b) ?=> a))
  println(sam((a, b) => a + b.length))
  println(Members().partial((a, b) => a))
  println(Members().sam((a, b) => a))
  println(Members().chain((a, b) => a))
  println(bounded(rows))
  println(generic(rows.map((a, b) => (x = a, y = b))))
