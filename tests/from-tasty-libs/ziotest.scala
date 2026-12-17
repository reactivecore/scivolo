import zio.test.*

case class State(count: Long, buckets: List[(Double, Long)])

object ZioTestMain:
  def main(args: Array[String]): Unit =
    val state = State(1L, List((1.0, 1L)))
    println(assertTrue(state.buckets.exists(_._2 > 0L)).isSuccess)
