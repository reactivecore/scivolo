//> using options -source:3.3
class Ctx(val n: Int)
case class Loc(line: Int)
object Loc {
  def make(using c: Ctx): Loc = Loc(c.n)
  given Loc = make
  given Ctx = new Ctx(7)
}

@main def latergivens(): Unit = println(summon[Loc])
