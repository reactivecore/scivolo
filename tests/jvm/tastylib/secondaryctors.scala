class Refs[T >: Null <: AnyRef, U <: Comparable[T]](a: T, b: Option[U]) {
  def this(a: T) = this(a, None)
  def first: T = a
}
