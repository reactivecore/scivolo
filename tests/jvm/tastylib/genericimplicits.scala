object GenericImplicits {
  implicit class Wrap[A](val xs: List[A]) extends AnyVal {
    def second: A = xs.tail.head
  }
  implicit class Bound[T <: AnyRef](private val x: T) {
    def same: T = x
  }
}
