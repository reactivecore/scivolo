import language.experimental.erasedDefinitions

def foo(x: Int, erased y: Int): Int = x
def bar(erased x: Int, y: Int): Int = y * 10

val fooF: (x: Int, erased y: Int) => Int = foo
val barG: (erased x: Int, y: Int) => Int = bar

def consumeBar(f: (erased x: Int, y: Int) => Int) = f(1, 2)

class C(base: Int) {
  def add(x: Int, erased y: String): Int = base + x
}

object erasedeta {
  def main(args: Array[String]): Unit = {
    println(fooF(1, 2))
    println(barG(3, 4))
    println(consumeBar(bar))
    println(consumeBar(barG))
    println(consumeBar((erased x: Int, y: Int) => y + 100))
    val c = new C(40)
    val add: (x: Int, erased y: String) => Int = c.add
    println(add(2, "unused"))
  }
}
