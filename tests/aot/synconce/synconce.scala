/** `synchronized` on receivers that the body or their own evaluation changes: each is evaluated once. */
object synconce {
  var lock: Object = new Object
  var calls = 0
  def next(): Object = { calls += 1; lock }
  def free(first: Object): Boolean = {
    var taken = false
    val t = new Thread(() => first.synchronized { taken = true })
    t.setDaemon(true)
    t.start()
    t.join(5000)
    taken && !Thread.holdsLock(first)
  }

  def replaced(to: Object): (String, Boolean) = {
    val first = lock
    val result = lock.synchronized { lock = to; "replaced" }
    (result, free(first))
  }
  def thrown(): (String, Boolean) = {
    val first = lock
    val result = try lock.synchronized { lock = new Object; throw new IllegalStateException("thrown") }
      catch { case e: IllegalStateException => e.getMessage }
    (result, free(first))
  }
  def returned(): String = { lock.synchronized { lock = new Object; return "returned" } }

  def main(args: Array[String]): Unit = {
    println(replaced(new Object))
    println(thrown())
    val first = lock
    println((returned(), free(first)))
    println((next().synchronized(calls), calls))
    println(next().synchronized(next().synchronized(calls)))
    var local: Object = new Object
    val before = local
    local.synchronized { local = null }
    println((local, free(before)))
    println(replaced(null))
    println(try { lock.synchronized(1) } catch { case e: NullPointerException => "npe" })
  }
}
