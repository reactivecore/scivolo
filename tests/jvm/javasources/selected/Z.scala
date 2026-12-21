package selected

object Outer {
  class Item { def size: Int = 1 }
  class Held[T](held: T) {
    class Inner { def value: T = held }
    def inner: Inner = new Inner
  }
}

class Box {
  class Part {
    class Piece { def weight: Int = 5 }
    def piece: Piece = new Piece
  }
  def part: Part = new Part
}
