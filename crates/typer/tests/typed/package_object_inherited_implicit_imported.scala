package q

package p {
  class C[A] {
    implicit def foo: M[A] = ???
  }

  object `package` extends C[String]

  object Inside {
    def compute[A](implicit m: M[A]): A = ???
    val v = compute
    val v1: String = v
  }
}

trait M[A]

object Test {
  def compute[A](implicit m: M[A]): A = ???

  import p.*
  val v = compute
  val v1: String = v
}
