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
def only(x: Cons[?, ?]): String = "Cons"
def id[T](x: T): T = x
def tailOf[A, B <: ColumnSet](c: Cons[A, B]): B = c.tail
def k1 = kind((one(1L) ++ one("a") ++ one(2)).tail)
val y = (one(1L) ++ one("a") ++ one(2)).tail
def k2 = kind(y)
def k3 = only((one(1L) ++ one("a") ++ one(2)).tail)
def k4 = kind(id((one(1L) ++ one("a") ++ one(2)).tail))
def k5 = kind((one(1L) ++ one("a") ++ one(2)).tail: Cons[?, ?])
def k6 = kind(tailOf(one(1L) ++ one("a") ++ one(2)))
