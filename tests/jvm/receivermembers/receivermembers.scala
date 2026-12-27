import scala.annotation.experimental

class Impl extends All {
  def inherited(k: Int) = k + 1
  def get = 1
  def wide = 2L
  def unit() = print("unit ")
  def f(x: Int) = "int" + x
  def f(x: String) = "string" + x
  def f(x: Int, y: Int) = "two" + (x + y)
  def id[T](t: T) = t
  def curried(a: Int)(b: String) = b + a
  val w = 2.5
  val s = "s"
}
class ClsImpl extends Cls { def get = 3; def name(p: String) = p + "!" }
object GenImpl extends Gen[Int] { def make(a: Int) = a * 2; def list(as: List[Int]) = as.sum }

trait Tag { def r: String }
abstract class Wide extends Narrow { type T; def f(x: Long): String = "long" + x }
class Both extends Wide with Tag { type T = Int; def f(x: Int) = "int" + x; def r = "r" }
class Hiding(r: String) extends Both { def own = r }

@experimental
trait Self { self: Wide & Tag => def ofSelf = Overloads.of(this) }

@experimental
object Hidden {
  opaque type O = Wide
  val o: O = new Both
  def ofOpaque = Overloads.of(o)
}

@experimental
def ofBounded[B <: Wide & Tag](b: B) = Overloads.of(b)

@experimental
@main def receivermembers(): Unit = {
  val impl: All = new Impl
  val p = Proxies.of[All](impl)
  p.unit()
  println(List(p.inherited(1), p.get, p.wide, p.f(1), p.f("a"), p.f(1, 2), p.id("t"), p.id(4), p.curried(1)("c"), p.w, p.s))

  val c = Proxies.of[Cls](new ClsImpl)
  println(List(c.get, c.name("n")))

  val g = Proxies.of[Gen[Int]](GenImpl)
  println(List(g.make(4), g.list(List(1, 2))))

  val seven: Num = Seven
  println(List(Receivers.lambda(Seven), Receivers.lambda(seven), Receivers.kept(seven), Receivers.quoted(seven)))
  println(Receivers.own)

  val both: Wide & Tag = new Both
  val refined: Wide { type T = Int } = new Both
  println(Overloads.of(both))
  println(Overloads.of(refined))
  println(ofBounded(new Both))
  println((new Both with Self).ofSelf)
  println(Hidden.ofOpaque)
  println(Overloads.of(new Hiding("hidden")))
}
