// Virtual threads that wait for an object the main thread constructs: in a thread's body, and in
// the uncaught exception handler that the carrier of a thread runs outside its continuation.
import java.util.concurrent.CountDownLatch
import java.util.concurrent.atomic.AtomicReference

object Started:
  val latch = new CountDownLatch(1)

object Slow:
  val value: Int =
    Started.latch.countDown()
    Thread.sleep(300)
    42

@main def vmodulewait(): Unit =
  Started.latch
  val (inBody, handled) = (new AtomicReference[String], new AtomicReference[String])
  Thread.setDefaultUncaughtExceptionHandler((_, e) => handled.set(s"${e.getMessage} ${Slow.value}"))
  val threads = Seq(
    Thread.ofVirtual().start { () =>
      Started.latch.await()
      inBody.set(s"body ${Slow.value}")
    },
    Thread.ofVirtual().start { () =>
      Started.latch.await()
      throw new RuntimeException("handler")
    }
  )
  println(s"main ${Slow.value}")
  threads.foreach(_.join())
  println(inBody.get)
  println(handled.get)
