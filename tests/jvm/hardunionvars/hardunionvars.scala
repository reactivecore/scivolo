object hardunionvars {
  trait Showable
  class Sym(val n: String) extends Showable { override def toString = n }
  class Ref(val n: Int) extends Showable { override def toString = s"#$n" }
  type Pseudo = Sym | Ref
  class Ctx
  def pseudo(i: Int)(using Ctx): Pseudo = if i % 2 == 0 then Sym(s"s$i") else Ref(i)
  def same(a: Pseudo, b: Pseudo): Boolean = a.toString == b.toString

  def dominators(parents: List[Int])(using Ctx): List[Pseudo] =
    val psyms = parents.map(pseudo)
    psyms.filter(p => psyms.exists(q => same(p, q)))

  trait Named[A] { def name: String }
  given Named[Showable] with { def name = "showable" }
  given Named[Sym | Ref] with { def name = "union" }
  def named[A](a: A)(using n: Named[A]): String = n.name
  def nullable[T](x: T | Null): T = x.asInstanceOf[T]
  def both[T](x: T & Showable): T = x

  def main(args: Array[String]): Unit = {
    given Ctx = Ctx()
    println(dominators(List(1, 2, 3)))
    println(List(4, 5).map(i => pseudo(i)).map(same(_, Sym("s4"))))
    val p: Sym | Ref = Sym("s")
    val a = nullable(p)
    val b = both(p)
    println(List(named(a), named(b)))
  }
}
