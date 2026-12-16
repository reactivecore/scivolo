// A virtual thread parks and is resumed, the example of #1018.
import java.util.concurrent.locks.LockSupport

@main def virtualpark(): Unit =
  val t = Thread.ofVirtual().start { () =>
    println("in " + Thread.currentThread().isVirtual)
    LockSupport.park()
    println("resumed")
  }
  Thread.sleep(100)
  LockSupport.unpark(t)
  t.join()
  println("done")
