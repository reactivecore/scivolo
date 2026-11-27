class Cell(val v: Int)
transparent inline def boxed(c: Cell) =
  val a: Set[c.v.type] = Set(c.v)
  a
def f(s: Set[Int]): String = "Set[Int]"
def f(s: Any): String = "Any"
def g = f(boxed(new Cell(4)))
