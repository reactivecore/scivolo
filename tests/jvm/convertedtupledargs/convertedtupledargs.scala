type Row = (a: Int, b: String)

trait Sam[A]:
  def run(a: A): Int

class Members:
  def generic[A, B](a: A, b: B, f: ((A, B)) => Int): String = s"member ${f((a, b))}"
  def namedElems[A, B](a: A, b: B, f: ((p: A, q: B)) => Int): String = s"member ${f((p = a, q = b))}"
  def sam[A, B](a: A, b: B, f: Sam[(A, B)]): String = s"member ${f.run((a, b))}"
  def repeated(fs: (((Int, String)) => Int)*): String = s"member ${fs.map(f => f((1, "r"))).sum}"
  def byName(x: Int, f: PartialFunction[Row, Int]): String = s"member ${f((a = x, b = "n"))}"
  def lazily(f: (=> Row) => Int): String = s"member ${f((a = 6, b = "l"))}"
  def nullable(f: (Row => Int) | Null): String = "member"
  def rest[T <: Tuple](t: T)(f: (Int *: String *: T) => Int): String = s"member ${f(7 *: "c" *: t)}"
  def context(f: ((Int, String)) ?=> Int): String = "member"
  def three(fs: (((Int, String, Int)) => Int)*): String = "member"

implicit class Converted(m: Members):
  def generic[A, B](a: A, b: B, f: (A, B) => Int): String = "conversion"
  def namedElems[A, B](a: A, b: B, f: (A, B) => Int): String = "conversion"
  def sam[A, B](a: A, b: B, f: (A, B) => Int): String = "conversion"
  def repeated(fs: ((Int, String) => Int)*): String = "conversion"
  def byName(x: Int, f: (Int, String) => Int): String = "conversion"
  def lazily(f: (Int, String) => Int): String = "conversion"
  def nullable(f: (Int, String) => Int): String = "conversion"
  def rest[T <: Tuple](t: T)(f: (Int, String) => Int): String = "conversion"
  def context(f: (Int, String) => Int): String = "conversion"
  def three(fs: ((Int, String) => Int)*): String = "conversion"

@main def convertedtupledargs =
  val m = Members()
  println(m.generic(1, "x", (a, b: String) => a + b.length))
  println(m.namedElems(2, "x", (a: Int, b) => a + b.length))
  println(m.sam(3, "x", (a, b: String) => a + b.length))
  println(m.repeated((a, b) => a, (a, b) => b.length))
  println(m.byName(f = (a, b) => a, x = 5))
  println(m.lazily((a, b) => a))
  println(m.nullable((a, b) => a))
  println(m.rest(EmptyTuple)((a, b) => a))
  println(m.context((a, b) => a))
  println(m.three((a, b) => a, (a, b) => b.length))
