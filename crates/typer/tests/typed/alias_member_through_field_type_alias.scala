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
def one[A](a: A): Single[A] = Cons(a, Empty)
def kind(x: ColumnSet): String = "ColumnSet"
def kind(x: Cons[?, ?]): String = "Cons"
val x = one(1L).++[Single[String]](one("a")).++[Single[Int]](one(2))
def k1 = kind(x.tail)
def k2 = kind(one[Long](1L).++[Single[String]](one[String]("a")).++[Single[Int]](one[Int](2)).tail)
