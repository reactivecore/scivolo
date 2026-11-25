abstract class Traverser:
  def traverse(x: Int): Unit

def run(k: Int, s: String): String =
  def info(x: Int): String = s"$s${x + k}"
  var out = ""
  new Traverser:
    var seen: List[Int] = Nil
    def traverse(x: Int) = seen = x :: seen
    traverse(1)
    traverse(2)
    seen.foreach(x => out += info(x))
    def twice(x: Int) = info(x) + info(x)
    List(3).foreach(x => List(x).foreach(y => out += twice(y)))
  out

class M:
  var c = 0
  def f(n: Int) =
    def g(x: Int) = x + n
    new AnyRef { List(1).foreach(x => c = g(x)) }

class MatchType(val k: Int):
  private var ctx: List[Int] = Nil

  def reduced(scale: Int): List[Int] =
    def info(x: Int): Int = x * scale + k
    new Traverser:
      var footprint: Set[Int] = Set()
      def traverse(x: Int) = footprint += x
      traverse(1)
      traverse(2)
      for x <- footprint do ctx = info(x) :: ctx
    ctx

@main def ctorlambdacaptures(): Unit =
  println(run(10, "v"))
  val m = M()
  m.f(41)
  println(m.c)
  println(MatchType(5).reduced(10))
