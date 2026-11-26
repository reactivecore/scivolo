package p

trait Outer:
  self: Other =>
  class Inner(val i: Int):
    def twice: Int = i * 2
  object Nested:
    class Deeper(val j: Int):
      def thrice: Int = j * 3
