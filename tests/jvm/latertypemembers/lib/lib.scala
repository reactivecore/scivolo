package caps

class Capability[T](val value: T, checkValue: Option[Any] = None) {
  def check(using c: Check[T]): c.Result = checkValue.getOrElse(throw new IllegalStateException).asInstanceOf[c.Result]
}

trait Check[T] {
  type Result <: Any

  def check(value: T): Result

  def checked(value: T): Capability[T] = Capability(value, Some(check(value)))
}
