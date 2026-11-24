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

@main def ctorlambdacaptures(): Unit = println(run(10, "v"))
