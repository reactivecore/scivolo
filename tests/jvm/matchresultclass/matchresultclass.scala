def mrElem[T <: Tuple](t: Int *: String *: T) = t(2)
def mrNext[T <: Tuple](t: Int *: T): Tuple.Elem[T, 0] = t(1)
def mrPair[T](t: (Int, T)) = t(1)
def mrId[T](t: T): T = t

def mrByName(x: => Tuple.Elem[(Double, Int), 0]) = x.getClass.getName

class MrBox[T](x: T):
  def get(): T = x

@main def matchresultclass(): Unit =
  println(mrElem((1, "a", 3.0)).getClass.getName)
  val x = mrElem((1, "a", 'c'))
  println(x.getClass.getName)
  println((mrElem((1, "a", 3.0)): Double).getClass.getName)
  println((mrElem((1, "a", 3.0)) + 1.0).getClass.getName)
  println(mrNext((1, 2L, "x")).getClass.getName)
  val tv: Int *: Double *: EmptyTuple = (1, 2.0)
  println(mrNext[Double *: EmptyTuple](tv).getClass.getName)
  println(mrPair((1, 3.0)).getClass.getName)
  println(mrId(3.0).getClass.getName)
  println(MrBox(3.0).get().getClass.getName)
  println(Seq(1L).apply(0).getClass.getName)
  println({ val z = 1; mrElem((z, "a", 3.0)) }.getClass.getName)
  println({ mrId(3.0) }.getClass.getName)
  println(mrByName({ println("by-name"); 4.0 }))
