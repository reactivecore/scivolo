package legacy

object Shapes:
  trait Sized:
    type T
    def size: Int

class Measured(s: Shapes.Sized { type T = Int }):
  def n: Int = s.size
