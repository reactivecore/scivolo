object N {
  class O { def name = "O" }
  class P(val i: Int) extends O
  class Q[A](val a: A)
}

object Types {
  opaque type A = N.O
  opaque type B = N.P
  opaque type C[X] = N.Q[X]
  type D = A

  def a(): A = new A
  def b(): B = new B(3)
  def c(): C[Int] = new C[Int](4)
  def d(): Any = new D
  def anonymous(): Any = new A { override def name = "anonymous" }
  def either(): A | B = new A
  def member(): Int = (new B(5)).i
}

@main def Main(): Unit =
  println(Types.a().getClass.getName)
  println(Types.b().getClass.getName)
  println(Types.c().getClass.getName)
  println(Types.d().getClass.getName)
  println(Types.anonymous().getClass.getSuperclass.getName)
  println(Types.either().getClass.getName)
  println(Types.member())
