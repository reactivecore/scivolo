package inl

class Helper:
  def help(x: Int): Int = x + 1

object Macros:
  inline def twice(x: Int): Int = Helper().help(x) * 2
  inline def named[T](x: T): String = x.toString
