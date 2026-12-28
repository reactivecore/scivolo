class Dispatcher extends lib.Dispatching

class Lazies extends lib.LazyToo with lib.`<:Lazy`[String]("o")

object Lazies extends lib.Lazy

class Access extends lib.Qualified

object patterntraits:
  def main(args: Array[String]): Unit =
    val t = new Dispatcher
    println(t.name)
    t.close()
    println(lib.Sums.sum((1, 2)))
    val l = new Lazies
    println((l.a, l.b, l.cd, l.i, l.s, l.k, l.cdToo, l.all))
    println((Lazies.a, Lazies.b, Lazies.cd))
    println(new Access().ght)
