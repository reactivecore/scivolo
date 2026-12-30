// Patterns on abstract and opaque types that take their element types from the bounds: applied
// intersections, named tuples and other opaque types.

def head[U[X] <: List[X] & Iterable[X]](x: U[String]): Int = x match { case h :: _ => h.length; case _ => 0 }
def value[U[X] <: Option[X] & Product](x: U[String]): Int = x match { case Some(h) => h.length; case _ => 0 }

trait Lists { type U[X] <: Serializable & List[X] }
def first(t: Lists)(x: t.U[String]): Int = x match { case h :: _ => h.length; case _ => 0 }

def repeated[R <: (a: Int, b: String) & Matchable](r: R): String = r match { case (a, b) => b * a }

trait Conf {
  type R <: (count: Int, text: String)
  def r: R
  def shown: String = { val (n, s) = r; s * n }
}

object Names {
  opaque type Low <: Middle = Int
  opaque type Middle <: High = Int
  opaque type High <: Int = Int
  opaque type Elems[X] <: Group[X] = List[X]
  opaque type Group[X] <: Iterable[X] = List[X]
  opaque type Named <: (a: Int, b: String) = (a: Int, b: String)
  def low: Low = 3
  def elems: Elems[Int] = List(9)
  def named: Named = (a = 2, b = "x")
}

@main def boundpatterns(): Unit = {
  println(head[List](List("one")))
  println(value[Option](Some("four")))
  println(first(new Lists { type U[X] = List[X] })(List("fives")))
  println(repeated((a = 2, b = "c")))
  println(new Conf { type R = (count: Int, text: String); def r = (count = 3, text = "d") }.shown)
  val middle: Names.Middle = Names.low
  println(middle + 1)
  println(Names.elems.head + 1)
  Names.named match { case (n, s) => println(s * n + Names.named.a) }
}
