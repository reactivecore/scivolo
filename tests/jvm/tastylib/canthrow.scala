import scala.annotation.experimental

class Failed extends Exception

@experimental class CanThrow {
  import language.experimental.saferExceptions
  def f(i: Int): Int throws Failed = if i > 0 then i else throw Failed()
  def g: Int = try f(1) catch case _: Failed => 0
  def h: Int = try f(1) + f(2) catch case _: Failed => 0
  type T = scala.CanThrow[Failed] ?=> Int
  def aliased(i: Int): T = if i > 0 then i else throw Failed()
  def written(i: Int): scala.CanThrow[Failed] ?=> Int = if i > 0 then i else throw Failed()
}
