class Box[+A](val a: A)
object Box { def of[A](a: => A)(implicit t: DummyImplicit): Box[A] = new Box(a) }
object schedulestates {
  def id[A](a: A): A = a
  def state[S](s: Schedule.WithState[S, Any, Any, Long])(implicit n: DummyImplicit): Schedule.WithState[S, Any, Any, Long] = s
  def main(args: Array[String]): Unit = {
    println(Stream.from(Schedule.forever *> Schedule.recurs(100000)).a)
    println(Stream.from(Schedule.forever && Schedule.recurs(3)).a)
    println(id(Schedule.recurs(4) *> Schedule.recurs(5)).out)
    println(state(Schedule.recurs(4) *> Schedule.recurs(6)).out)
    println(Box.of(Schedule.recurs(4) *> Schedule.recurs(7)).a.out)
    val s = Schedule.recurs(4) *> Schedule.forever *> Schedule.recurs(8)
    println(id(s).out)
    val t: Schedule.WithState[((Long, Long), Long), Any, Any, Long] = id(Schedule.recurs(4) *> Schedule.forever *> Schedule.recurs(9))
    println(t.out)
    val any: Schedule[Any, Any, Long] = Schedule.recurs(10)
    println(id(any *> any).out)
    println(List(1).map(i => Schedule.recurs(i) *> any).map(_.out))
  }
}
