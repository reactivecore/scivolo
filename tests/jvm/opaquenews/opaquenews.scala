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

@main def opaquenews(): Unit =
  println(Types.a().getClass.getSimpleName)
  println(Types.b().getClass.getSimpleName)
  println(Types.c().getClass.getSimpleName)
  println(Types.d().getClass.getSimpleName)
  println(Types.anonymous().getClass.getSuperclass.getSimpleName)
  println(Types.either().getClass.getSimpleName)
  println(Types.member())
