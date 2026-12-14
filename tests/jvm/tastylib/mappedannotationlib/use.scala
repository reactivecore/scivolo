object Use {
  val a = A.a
  val b = M.b
  val h = M.h(1)
  val c = M.c
  val x = M.two(8, 'x')
  val d = M.d
  def q[V](v: V) = M.poly(v)
  val cm = new C("cm", 4)
  val m = cm.m
  val i = cm.p
  val cq = cm.q
  val nm = N.m
  val np = N.p
  val o = N.outer(1.5, 2)
  val block = Escaping.block
  val local = Escaping.local
  val sum = Escaping.sum
  val box = Escaping.box
  val lambda = Escaping.lambda
  val again = Escaping.again
  val inner = Escaping.inner
  val pattern = Escaping.pattern
  val closed: Int = M.closed
  def main(args: Array[String]): Unit = {
    println(a)
    println((b, h, c, x, d, q(1), closed))
    println((m, i, cq, nm, np, o))
    println((block, local, sum(1, 2), box.v))
    println((lambda.v, again.v, inner.v, pattern.v, Escaping.four))
  }
}
