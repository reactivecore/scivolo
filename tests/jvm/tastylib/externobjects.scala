import scala.scalanative.unsafe.*

@extern object CMath {
  def abs(x: CInt): CInt = extern
  extension (x: Int) def twice: Int = x * 2
}
