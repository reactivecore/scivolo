package lib {
  trait Eq[A] { def same(a: A, b: A): Boolean }
  object Eq { def derived[A]: Eq[A] = new Eq[A] { def same(a: A, b: A) = a == b } }
}

package object api {
  type Eq[A] = lib.Eq[A]
  type Same[A] = Eq[A]
  val Eq = lib.Eq
}
