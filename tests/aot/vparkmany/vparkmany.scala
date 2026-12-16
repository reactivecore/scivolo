import java.util.concurrent.CountDownLatch
import java.util.concurrent.locks.LockSupport

@main def vparkmany(): Unit =
  val count = 10000
  val parked = new CountDownLatch(count)
  val threads = (0 until count).map { _ =>
    Thread.ofVirtual().start { () =>
      parked.countDown()
      LockSupport.park()
    }
  }
  parked.await()
  threads.foreach(LockSupport.unpark)
  threads.foreach(_.join())
  println(threads.forall(_.isVirtual))
