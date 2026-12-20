class D(framing: [x] => List[x] => Int):
  def framing(f: String): String = "method string " + f
  def framing(a: Int, b: Int): String = s"method two $a $b"
  def run(): Unit =
    println(framing(List(1, 2)))
    println(framing("s"))
    println(framing(1, 2))
class E(g: [x] => (List[x], Int) => Int):
  def g(f: [x] => (List[x], Int) => Int): String = "method poly"
  def run(): Unit =
    println(g(List('a'), 3))
    println(g([x] => (l: List[x], n: Int) => n))
@main def overloadedpolyvalue(): Unit =
  new D([x] => (l: List[x]) => l.size).run()
  new E([x] => (l: List[x], n: Int) => l.size + n).run()
