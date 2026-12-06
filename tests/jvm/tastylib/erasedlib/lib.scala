import scala.annotation.experimental

class Failed extends Exception

@experimental object Lib {
  import language.experimental.saferExceptions
  import language.experimental.erasedDefinitions
  def run(body: CanThrow[Failed] ?=> Int): Int = try body catch case _: Failed => -1
  def run2(body: (erased x: Int, y: String) ?=> Int): Int = body(using 0, "ab")
}
