package ctxlib

object Lib:
  def plain(n: Int): String ?=> Int = n + summon[String].length
  def twice(n: Int): String ?=> Long ?=> Int = n + summon[String].length + summon[Long].toInt
