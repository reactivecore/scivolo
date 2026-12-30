trait Shown[A] { def text: String }
object Shown:
  given Shown[Nothing] = new { def text = "Nothing" }
  given Shown[Any] = new { def text = "Any" }

class Invariant[A]
def shown[A](x: Invariant[A])(using s: Shown[A]): String = s.text

@main def literalresults(): Unit =
  val sets = (x: Int) => if x > 1 then Set(x) else Set.empty
  val set: Set[Int] = sets(2)
  println(set)
  val maps = (x: Int) => if x > 1 then Map(x -> "a") else Map.empty
  println(maps(2).map((k, v) => k + v.length))
  val nested = (x: Int) => (y: Int) => if x > y then Set(x) else Set.empty
  val inner: Set[Int] = nested(2)(1)
  println(inner)
  val contextual = (x: Int) ?=> if x > 1 then Set(x) else Set.empty
  given Int = 4
  val given4: Set[Int] = contextual
  println(given4)
  val open = (x: Int) => Invariant()
  val polymorphic = [T] => (x: T) => Invariant()
  println(shown(open(1)) + shown(polymorphic(1)))
  val pair = (x: Int) => (List(), x)
  println(pair(2))
