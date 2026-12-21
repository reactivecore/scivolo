package p:
  class Cell[A](val value: A):
    private[p] def to[B >: A](b: B): List[B] = List(value, b)
  object Cell:
    inline def to[A](c: Cell[A], a: A): List[Any] = c.to[Any](a)
@main def boundedinlineaccessors(): Unit = println(p.Cell.to(new p.Cell("c"), "d"))
