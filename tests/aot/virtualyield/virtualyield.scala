// More virtual threads than processors yield forever, each on its carrier, and one more runs.
import java.util.concurrent.CountDownLatch

@main def virtualyield(): Unit =
  val yielders = Runtime.getRuntime().availableProcessors() + 1
  val yielding = new CountDownLatch(yielders)
  for _ <- 0 until yielders do
    Thread.ofVirtual().start { () =>
      yielding.countDown()
      while true do Thread.`yield`()
    }
  yielding.await()
  val ran = new CountDownLatch(1)
  Thread.ofVirtual().start(() => ran.countDown())
  ran.await()
  println("all ran")
