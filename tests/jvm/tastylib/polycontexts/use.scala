import polylib.*

class Own extends Base {
  def shown: Shown = [A] => (s: Show[A]) ?=> (a: A) => "own" + s.show(a)
  override def sized: [A] => (List[A], Int) ?=> Int = [A] => (l: List[A], i: Int) ?=> l.size * i
}

@main def Use(): Unit = {
  println(Lib(new Own().shown))
  println(Lib(Lib.base.shown))
  println(new Own().sized[Int](using List(1, 2), 5))
  println(Lib.base.sized[Int](using List(1, 2), 5))
  println(Lib.base.result([B] => (b: B) ?=> ("r", b), "x"))
  println(Lib.dependent[Int](using List(3)).head)
  println(Lib.inlined([A] => (a: A) ?=> List(a, a)))
  given List[Int] = List(6, 7)
  println(Lib.bounded[Int])
  println(Lib.dependent[Int].size)
}
