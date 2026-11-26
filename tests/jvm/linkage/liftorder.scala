class D {
  def m1(): Int = {
    class InM { def a = { def ma(x: Int) = x; ma(1) }; val b = { def mb(x: Int) = x; mb(2) } }
    new InM().a
  }
  println({
    class InS { def c = { def sc(x: Int) = x; sc(3) } }
    new InS().c
  })
  def m2(): Int = { def own(x: Int) = x; own(4) }
  val v: Int = {
    class InV { def d = { class Deep { def e = { def de(x: Int) = x; de(5) } }; new Deep().e } }
    new InV().d
  }
  lazy val lz: Int = {
    class InL { def f = { def lf(x: Int) = x; lf(6) } }
    new InL().f
  }
  val w: Int = { def vw(x: Int) = x; vw(7) }
}
