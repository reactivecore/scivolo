trait T { type X; def x: X }
class I extends T { type X = Int; def x = 1 }
class S extends T { type X = String; def x = "s" }
trait R { def m(y: T): Any }

object Test:
  def pick(a: Any): String = "any"
  def pick(a: String): String = "string"

  val curried: (x: T) => (y: T) => (x.X, y.X) = x => y => (x.x, y.x)
  val refined: (x: T) => R { def m(y: T): (x.X, y.X) } =
    x => new R { def m(y: T): (x.X, y.X) = (x.x, y.x) }
  val independent: (x: T) => R { def m(y: T): (Int, y.X) } =
    x => new R { def m(y: T): (Int, y.X) = (2, y.x) }
  type Known = T { type X = Int }
  val known: (x: Known) => R { def m(y: T): (x.X, y.X) } =
    x => new R { def m(y: T): (x.X, y.X) = (x.x, y.x) }

  def main(args: Array[String]): Unit =
    println(pick(curried(I())(S())._2))
    println(pick(List(I()).map(curried).head(S())._2))
    println(pick(List(I()).map(refined).head.m(S())._2))
    println(pick(List(I()).map(independent).head.m(S())._2))
    println(pick(List(I()).map(known).head.m(S())._2))
