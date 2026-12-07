object Opq {
  println("init Opq")
  opaque type O = String
  final val k = classOf[O]
  final val n = 3
  final val s = classOf[String]
  final val ko: Class[O] = classOf[O]
  def inside: String = k.getName
}

object Pl {
  println("init Pl")
  final val k = classOf[String]
  class In
  final val ki = classOf[In]
}

object Outer {
  opaque type X = String
  object O {
    println("init Outer.O")
    final val k = classOf[X]
  }
  def f = O.k.getName
}

trait T {
  class E
  final val k = classOf[E]
}
object Ot extends T { println("init Ot") }

class Gen[A] { final val k = classOf[List[A]] }
object Og extends Gen[Int] { println("init Og") }

class Encl {
  trait U { final val k = classOf[Encl.this.X] }
  class X
  object O extends U { println("init Encl.O") }
  def f = O.k.getName
}

object finalvalfold {
  def main(args: Array[String]): Unit = {
    println("start")
    println(Opq.n)
    println(Opq.s.getName)
    println(Pl.k.getName)
    println(Opq.k.getName)
    println(Opq.ko.getName)
    println(Opq.inside)
    println(Pl.ki.getName)
    println(Outer.f)
    println(Outer.O.k.getName)
    println(Ot.k.getName)
    println(Og.k.getName)
    val e = new Encl
    println(e.f)
    println(e.O.k.getName)
  }
}
