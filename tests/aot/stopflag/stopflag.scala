// A thread that spins until another clears its `@volatile` flag, in an executable built with
// `--multithreading`: the store becomes visible to the loop, which ends.

class Spinner extends Thread:
  @volatile var running = true
  @volatile var started = false
  var spins = 0L

  override def run(): Unit =
    started = true
    while running do spins += 1

@main def stopflag(): Unit =
  for _ <- 1 to 3 do
    val s = Spinner()
    s.start()
    while !s.started do ()
    Thread.sleep(20)
    s.running = false
    s.join(10000)
    println(s"stopped: ${!s.isAlive}, spun: ${s.spins > 0}")
