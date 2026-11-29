trait Sink:
  def put(e: String): Unit

def each(xs: List[String], f: Sink): Unit =
  xs.foreach(f.put)

class Bag(val items: StringBuilder, val name: String):
  def this(xs: List[String]) =
    this(new StringBuilder, "copy")
    each(xs, e => items.append(name + ":" + e + " "))

  def this(xs: List[String], n: Int) =
    this(new StringBuilder, "times")
    for _ <- 1 to n do each(xs, e => items.append(e + n + " "))

object Ctorlambdas:
  def main(args: Array[String]): Unit =
    println(new Bag(List("a", "b")).items)
    println(new Bag(List("a", "b"), 2).items)
