object Ids {
  opaque type Id = Int
  class H(val i: Id) { class K(val j: Id); def next: H = new H(i + 1) }
  class G(j: Id) extends H(j)
  class Box[T](val i: T)
  object Inside {
    println("Inside")
    class L(val j: Id)
    transparent inline def made: L = new L(9)
  }
  object Named {
    opaque type Name = String
    def name: Name = "n"
    class N(val i: Id, val name: Name)
    transparent inline def made: N = new N(mk, name)
    inline def both: (Id, Name) = (mk, name)
  }
  trait Factory { transparent inline def of(v: Id) = new H(v) }
  object Made extends Factory
  object Late {
    println("Late")
    class M(val j: Id)
    inline def made: M = new M(7)
  }
  def late: Id = { println("late"); Late.made.j }
  def mk: Id = 1

  transparent inline def plain: H = new H(mk)
  transparent inline def inferred = new H(mk)
  transparent inline def listed = List(new H(2))
  transparent inline def boxed = new Box[H](new H(3))
  transparent inline def function = (h: H) => new H(h.i + 1)
  transparent inline def inner = { val h = new H(1); new h.K(4) }
  transparent inline def chosen(inline b: Boolean): H = inline if b then new H(1) else new G(5)
  transparent inline def anonymous: H = new H(6) { override def next: H = new H(60) }
  transparent inline def twice: H = plain
}
