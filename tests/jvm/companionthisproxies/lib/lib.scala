package companions

opaque type Board = Long
object Board {
  def apply(l: Long): Board = l
  extension (a: Board) {
    def nonEmpty: Boolean = a != 0L
    inline def meets(o: Board): Boolean = (a & o).nonEmpty
  }
}
