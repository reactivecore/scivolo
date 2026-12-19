/** `synchronized` on `null`: it throws before the body runs and leaves other locks free, also with other threads
 *  (argument `threads`). */
object syncnull {
  @noinline def none(): Object = null
  def attempt(body: => Any): Any = try body catch { case e: NullPointerException => "npe" }

  class Account(var sum: Int) { def add(other: Account, n: Int): Int = other.synchronized { other.sum += n; other.sum } }

  def main(args: Array[String]): Unit = {
    val threads = args.contains("threads")
    if (threads) inThread(println(attempt(none().synchronized(1))))

    var ran = false
    println(attempt((null: Object).synchronized { ran = true; 1 }))
    println(attempt(try none().synchronized { ran = true } finally println("finally")))
    println(ran)

    val account = new Account(1)
    println(List(attempt(account.add(account, 2)), attempt(account.add(null, 2)), attempt(account.add(account, 3))))
    println(attempt(account.synchronized(none().synchronized(1))))
    if (threads) inThread(println(account.add(account, 4)))
  }

  def inThread(body: => Unit): Unit = {
    val t = new Thread(() => body)
    t.start()
    t.join()
  }
}
