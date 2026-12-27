object Loop:
  opaque type Exit = Int
  def two: Exit = 2
  def plus(e: Exit, n: Int): Exit = e + n
  extension (e: Exit) def value: Int = e
  inline def context(inline op: Exit ?=> Unit): Unit = op(using two)
  inline def exit()(using e: Exit): Unit = println(e)
  inline def plain(inline op: Exit => Exit): Exit = op(two)
  inline def sum(inline op: Exit => Int): Int = op(two) + 1
  inline def add(inline op: Exit => Exit): Int = op(two) + 1
  inline def poly(inline op: [T] => (T, Exit) => T): String = op[String]("s", two)
  inline def byNameFunction(inline op: (=> Exit) => Unit): Unit = op(two)
  inline def value(op: Exit => Unit): Unit = op(two)
  inline def twice(inline op: Exit => Unit): Unit = { op(two); op(3) }
  inline def list(inline op: List[Exit] => List[Exit]): List[Int] = op(List(1, 2)).map(_ + 1)
