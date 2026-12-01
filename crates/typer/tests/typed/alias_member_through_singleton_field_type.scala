sealed trait ColumnSet:
  type Append[That <: ColumnSet] <: ColumnSet
  def ++[That <: ColumnSet](that: That): Append[That]
case object Empty extends ColumnSet:
  type Append[That <: ColumnSet] = That
  def ++[That <: ColumnSet](that: That): Append[That] = that
case class Cons[A, B <: ColumnSet](head: A, tail: B) extends ColumnSet:
  type Append[That <: ColumnSet] = Cons[A, tail.Append[That]]
  def ++[That <: ColumnSet](that: That): Append[That] = Cons(head, tail ++ that)
type E = Empty.type
type Single[A] = Cons[A, E]
object Test:
  def one[A](a: A): Single[A] = Cons(a, Empty)
  def kind(x: ColumnSet): String = "ColumnSet"
  def kind(x: Cons[?, ?]): String = "Cons"
  def tailOf[A, B <: ColumnSet](c: Cons[A, B]): B = c.tail
  def run(): List[String] =
    val l = one(1L)
    val s = l ++ one("a")
    val schema = one(1L) ++ one("a")
    List(kind(s.tail), kind(tailOf(s)), kind(schema.tail), kind(tailOf(one(1L) ++ one("a"))))
