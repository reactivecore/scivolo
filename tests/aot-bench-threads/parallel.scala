// Prints the time two CPU-bound tasks take on one thread and on two, the best of three rounds each:
// `just aot-src tests/aot-bench-threads parallel`.
object parallel {
  val Steps = 400000000L
  val Rounds = 3

  @volatile var sink = 0L

  def mix(seed: Long): Long = {
    var h = seed
    var i = 0L
    while (i < Steps) { h = (h ^ i) * 1099511628211L; i += 1 }
    h
  }

  def oneThread(): Long = {
    val start = System.nanoTime()
    sink = mix(1) + mix(2)
    System.nanoTime() - start
  }

  def twoThreads(): Long = {
    val start = System.nanoTime()
    val threads = Seq(1L, 2L).map(seed => new Thread(() => sink = mix(seed)))
    threads.foreach(_.start())
    threads.foreach(_.join())
    System.nanoTime() - start
  }

  def main(args: Array[String]): Unit = {
    val one = (1 to Rounds).map(_ => oneThread()).min / 1000000
    val two = (1 to Rounds).map(_ => twoThreads()).min / 1000000
    println(s"one thread $one ms, two threads $two ms, x${"%.2f".format(two.toDouble / one)}")
  }
}
