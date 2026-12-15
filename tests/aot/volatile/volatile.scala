// Dekker's mutual exclusion through two `@volatile` flags, in an executable built with
// `--multithreading`: each thread raises its flag, then enters if the other's is down. Sequential
// consistency of volatile accesses lets at most one of them in per round.

class Dekker:
  @volatile var flag0 = false
  @volatile var flag1 = false
  @volatile var round = 0
  @volatile var done0 = 0
  @volatile var done1 = 0
  var in0 = false
  var in1 = false

  def play(me: Int, rounds: Int): Unit =
    for i <- 1 to rounds do
      while round != i do ()
      if me == 0 then
        flag0 = true
        in0 = !flag1
        done0 = i
      else
        flag1 = true
        in1 = !flag0
        done1 = i

@main def volatile(): Unit =
  val rounds = 100000
  val d = Dekker()
  val threads = Seq(0, 1).map(me => Thread(() => d.play(me, rounds)))
  threads.foreach(_.start())
  var both = 0
  for i <- 1 to rounds do
    d.flag0 = false
    d.flag1 = false
    d.round = i
    while d.done0 != i || d.done1 != i do ()
    if d.in0 && d.in1 then both += 1
  threads.foreach(_.join())
  println(s"rounds: $rounds")
  println(s"both in: $both")
