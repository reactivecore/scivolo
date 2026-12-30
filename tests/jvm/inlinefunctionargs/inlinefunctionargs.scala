trait Ev { def e: Int }
given ev: Ev = new Ev { def e = 7 }
trait W { def w: String }
object Same {
  transparent inline def any(x: Any): x.type = x
  transparent inline def function(x: Int => Int): x.type = x
  transparent inline def list[A](x: List[A]): x.type = x
  transparent inline def name(x: => String): String = x + x
}
trait Holder { type T; def value: T }

/** Functions, methods and blocks as arguments of transparent inline methods whose result is the argument. */
object inlinefunctionargs {
  def mk: W = new W { def w = "mk" }
  def main(args: Array[String]): Unit = {
    given cf: (Ev ?=> W) = new W { def w = "cf" + summon[Ev].e }
    println(summon[Ev ?=> W].w)
    given two: (Ev ?=> Int ?=> String) = "two" + summon[Ev].e + summon[Int]
    given Int = 5
    println(summon[Ev ?=> Int ?=> String])
    println(summon[Int => Int](using (x: Int) => x + 1)(1))
    println(summon[Int => Int](using x => x + 2)(1))
    println(Same.function(_ + 3)(1))
    println(Same.any((x: Int) => mk).asInstanceOf[Int => W](1).w)
    println(Same.any({ val y = 1; y + 4 }))
    println(Same.any({ def f(i: Int) = i; f(6) }))
    println(Same.any({ def f: Int = 7; () => f })())
    println(Same.any(try mk catch { case e: Throwable => mk }).w)
    println(Same.any(mk match { case w => w.w }))
    println(Same.any((x: Int) => (y: Int) => x + y)(3)(5))
    println(Same.list(List(1, 2).map(x => x * 2)).sum)
    println(Same.list({ val l = List("a"); l.map(_ + "b") }).head)
    println(Same.name({ val f = (i: Int) => i.toString; f(3) }))
    println(Same.any({ case 1 => "one"; case _ => "other" }: PartialFunction[Int, String])(1))
    val h: Holder { type T = Int } = Same.any(new Holder { type T = Int; def value = 9 })
    println(h.value + 1)
    println(Same.any([A] => (a: A) => List(a))(1))
  }
}
