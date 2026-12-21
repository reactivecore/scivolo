package chess
package format

object Fen {
  export format.{ FullFen as Full }
}

opaque type FullFen = String
object FullFen {
  def apply(s: String): FullFen = s
  extension (f: FullFen) def value: String = f
}
