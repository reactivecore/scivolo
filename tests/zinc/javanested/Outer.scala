package jn

object Outer:
  class Item { def size: Int = 1 }
  trait Named[T] { def named(t: T): T = t }

class Base { class In { def depth: Int = 2 } }
class Mid extends Base
