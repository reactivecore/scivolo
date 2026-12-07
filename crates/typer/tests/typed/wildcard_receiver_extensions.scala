class SS
class Ctx
case class Setting[T](v: T)
object Setting:
  extension [T](s: Setting[T]) def value(using Ctx): String = s"companion ${s.v}"

case class Lone[T](v: T)

trait Cmd:
  extension [T](s: Setting[T]) protected def value(using ss: SS): String = s"local ${s.v}"
  extension [T](s: Lone[T]) def value(using ss: SS): String = s"local ${s.v}"
  def onlySS(s: Setting[?])(using SS): Any = s.value
  def both(s: Setting[?])(using SS, Ctx): Any = s.value
  def bothTyped(s: Setting[?])(using SS, Ctx): String = s.value
  def bothDirect(s: Setting[?])(using SS, Ctx): Any = value(s)
  def loneBoth(s: Lone[?])(using SS, Ctx): Any = s.value
  def bothInt(s: Setting[Int])(using SS, Ctx): Any = s.value
