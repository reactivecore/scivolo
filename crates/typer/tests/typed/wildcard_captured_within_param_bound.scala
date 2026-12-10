object WildcardCapturedWithinParamBound {
  trait Bound[A, B <: A]
  trait Bind[A] {
    def bad[B <: A](bound: Bound[A, B], b: B) = b
  }
  def up[T <: U, U](t: T): U = {
    lazy val bound: Bound[U, ? >: T] = ???
    def bind = new Bind[U] {}
    bind.bad(bound, t)
  }
}
