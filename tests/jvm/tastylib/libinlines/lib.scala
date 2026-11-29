object Thrice:
  def of(i: Int): Int = i * 3

object Tw:
  transparent inline def go(i: Int): Int = Thrice.of(i) + Thrice.of(1)
