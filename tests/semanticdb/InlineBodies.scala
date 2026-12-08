package sdb.inlines

object Ops:
  transparent inline def twice(inline x: Int): Int = x * 2

  @deprecated("use twice", "1.0")
  transparent inline def thrice(x: Int): Int =
    val y: Int = x
    y * 3

  inline def plain(x: Int): Int = x + 1

  def use: Int = twice(2) + thrice(3) + plain(4)
