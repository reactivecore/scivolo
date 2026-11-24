trait S[+A] extends Any
trait Ops[+A, +C <: L[A] & Ops[A, C]] extends Any with S[A]
trait L[+A] extends S[A] with Ops[A, L[A]] {
  override def toString = "L"
}

object universalcycleparents {
  def main(args: Array[String]): Unit = {
    val l = new L[Int] {}
    println((l, l.isInstanceOf[Ops[?, ?]]))
  }
}
