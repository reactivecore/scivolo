// `x += y` is `x = x + y` where the `+=` that `x` has does not take `y`.

import scala.collection.mutable

case class Text(s: String) {
  def +=(i: Int): Unit = println("count " + i)
  def +(t: String): Text = Text(s + t)
  def +(f: Int => Int): Text = Text(s + f(1))
}
class Holder(var text: Text)
class Table {
  val texts = mutable.Map(1 -> Text("one"))
  def apply(i: Int): Text = { println("apply " + i); texts(i) }
  def update(i: Int, t: Text): Unit = { println("update " + i + " " + t.s); texts(i) = t }
}

def holder(h: Holder): Holder = { println("holder"); h }
def index(): Int = { println("index"); 1 }

@main def assignmentcalls(): Unit = {
  var x = Text("a")
  x += 1
  x += "b"
  x += { println("argument"); "c" }
  x += (i => i + 41)
  println(x)

  x += {
    val part = "d"
    def twice = part + part
    class Local { override def toString = "Local" }
    val anon = new Object { override def toString = "Anon" }
    var y = Text("y")
    y += twice
    y.s + Local() + anon
  }
  List("p", "q").foreach(e => x += { val w = e * 2; w })
  println(x)

  val h = Holder(Text("h"))
  holder(h).text += "i"
  holder(h).text += 2
  println(h.text)
  val t = Table()
  t(index()) += "z"
  t(index()) += 5
  println(t.texts)
}
