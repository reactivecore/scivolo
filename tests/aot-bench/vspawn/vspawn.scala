// Virtual threads that start and join short virtual threads, the program of #1061 with a fixed
// number of rounds.
import java.util.concurrent.CountDownLatch
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.locks.LockSupport

object vspawn {
  val Workers = 2000
  val Rounds = 150

  def main(args: Array[String]): Unit = {
    val rounds = new AtomicLong()
    val ended = new CountDownLatch(Workers)
    for (_ <- 1 to Workers)
      Thread.ofVirtual().start { () =>
        var i = 0
        while (i < Rounds) {
          LockSupport.parkNanos(1000000L)
          Thread.ofVirtual().start(() => ()).join()
          rounds.incrementAndGet()
          i += 1
        }
        ended.countDown()
      }
    ended.await()
    println(rounds.get())
  }
}
