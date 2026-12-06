import scala.annotation.experimental

class Failed extends Exception

@experimental object CanThrow {
  import language.experimental.saferExceptions
  def f(i: Int): Int throws Failed = if i > 0 then i else throw Failed()
  def g: Int = try f(1) catch case _: Failed => 0
}
