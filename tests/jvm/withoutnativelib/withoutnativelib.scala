import java.util.concurrent.TimeUnit

class Failure(msg: String) extends Exception(msg)

class Box {
  private var item: Option[Int] = None
  def put(i: Int): Unit = synchronized {
    item = Some(i)
    notifyAll()
  }
  def take(): Int = synchronized {
    while item.isEmpty do wait(10L)
    val i = item.get
    item = None
    i
  }
}

@main def withoutnativelib(): Unit =
  val o = new Object
  println(o.hashCode == o.hashCode)
  val failure = new Failure("boom")
  val ref: AnyRef = failure
  println(ref.isInstanceOf[Throwable])
  println(failure.getStackTrace.length > 0)
  val filled: Throwable = failure.fillInStackTrace()
  println(filled.getMessage)
  try throw failure
  catch case f: Failure => println(s"caught ${f.getMessage}")
  val units: Array[TimeUnit] = classOf[TimeUnit].getEnumConstants
  println(units.length)
  val box = new Box
  box.put(3)
  println(box.take())
