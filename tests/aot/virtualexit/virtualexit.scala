// The program ends while virtual threads are parked, sleep, yield or compute: by the return of main,
// or by `System.exit` with the code of the argument.
import java.util.concurrent.CountDownLatch
import java.util.concurrent.locks.LockSupport

val Each = 4

@main def virtualexit(args: String*): Unit =
  val started = new CountDownLatch(3 * Each + 1)
  def start(body: => Unit): Unit = Thread.ofVirtual().start { () =>
    started.countDown()
    body
  }
  for _ <- 0 until Each do
    start(while true do LockSupport.park())
    start(while true do Thread.sleep(1))
    start(while true do Thread.`yield`())
  var spins = 0L
  start(while true do spins += 1)
  started.await()
  println("main ends")
  if args.nonEmpty then System.exit(args.head.toInt)
