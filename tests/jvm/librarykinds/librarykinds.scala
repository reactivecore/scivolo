@main def librarykinds(): Unit =
  val sized: Sized = ListSized()
  println(sized.unary[List](Array(Nil, Nil)))
  val lists = ListSized()
  def member(s: Sized)(x: Array[s.H[Int]]): Int = s.member(x)
  println(member(lists)(Array(Nil)))

  println((new Both with Hidden with Shown {}).c)
  val bus = new IntBus {}
  println(bus.publish(bus.twice(4)))

  println(show(next(Loop)) + " " + show(third(Start())))
  println(send(next(Loop), 7) + 1)

  val trees: List[Tree[Any]] = List(Leaf("a"), Leaf("b"))
  val typed: List[Tree[Int]] = trees.map(t => t.typed(1))
  println(typed.map(_.text))
  println(Array(Lists().on).getClass == classOf[Array[List[?]]])
  val reversed: Ordering[Int] = new Sorted { def compare(x: Int, y: Int) = y - x }
  println(List(1, 3, 2).sorted(using reversed))
