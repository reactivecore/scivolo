object Counter:
  private var next: Int = 0

class Counter:
  private var id: Int = -1
  def init(): this.type =
    this.id = Counter.next
    Counter.next += 1
    this
  def get: Int = id

object Test:
  def made(): Counter =
    println("made")
    Counter()

  def main(args: Array[String]): Unit =
    made().init()
    println(made().init().get)
    println(Counter().init().get)
    println(java.lang.Integer.parseInt("42"))
