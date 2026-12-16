// Virtual threads read an object whose constructor sleeps in another virtual thread: each reads
// the constructed value, and the constructor runs once.
import java.util.concurrent.atomic.AtomicInteger

val constructions = new AtomicInteger

object Slow:
  val value: Int =
    constructions.incrementAndGet()
    Thread.sleep(200)
    42

val Readers = 16

@main def modulepark(): Unit =
  val values = new Array[Int](Readers + 1)
  val first = Thread.ofVirtual().start(() => values(0) = Slow.value)
  Thread.sleep(50)
  val readers = Array.tabulate(Readers)(i => Thread.ofVirtual().start(() => values(i + 1) = Slow.value))
  first.join()
  readers.foreach(_.join())
  println(s"values ${values.distinct.mkString(" ")}")
  println(s"constructions ${constructions.get}")
