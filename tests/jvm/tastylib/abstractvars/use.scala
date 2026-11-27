class MockInput extends Input {
  private var stored = "initial"
  def value: String            = stored
  def value_=(v: String): Unit = stored = v
}

class Clicks extends Counter {
  var count: Int = 0
}

abstract class Base extends Field {
  def show: String = s"$label $text"
}

class Labelled extends Base {
  var text: String = "t"
}

object Use {
  def main(args: Array[String]): Unit = {
    val input = new MockInput
    val e: Input = input
    e.value = "direct"
    println(input.value)
    val setter: (Input, String) => Unit = (e, v) => e.value = v
    setter(input, "lambda")
    println(input.value)
    val c: Counter = new Clicks
    c.count += 2
    println(c.count)
    val f: Field = new Labelled
    f.text += "!"
    println(f.asInstanceOf[Base].show)
  }
}
