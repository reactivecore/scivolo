def run(k: Int, s: String): String =
  def info(x: Int): String = s"$s${x + k}"
  var out = ""
  new AnyRef:
    List(1, 2).foreach(x => out += info(x))
    List(3).foreach(x => out += x)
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
    new AnyRef { List(1, 2).foreach(x => ctx = info(x) :: ctx) }
    ctx

object O:
  var s = 0
  def e(n: Int): Int =
    def info(x: Int): Int = x + n
    new AnyRef { List(1).foreach(x => s += info(x)) }
    s

@main def ctorlambdas(): Unit =
  println(run(10, "v"))
  val m = M()
  m.f(41)
  println(m.c)
  println(MatchType(5).reduced(10))
  println(O.e(5))
