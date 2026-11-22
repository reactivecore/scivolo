class SS
class Ctx
case class Setting[T](v: T)
object Setting:
  extension [T](s: Setting[T]) def value(using Ctx): String = s"companion ${s.v}"

trait Cmd:
  extension [T](s: Setting[T]) protected def value(using ss: SS): String = s"local ${s.v}"
  def f(s: Setting[?])(using SS): Any = s.value
  def g(s: Setting[?])(using SS, Ctx): Any = s.value

object C extends Cmd

@main def wildcardextensions =
  given SS = SS()
  given Ctx = Ctx()
  println(C.f(Setting(4)))
  println(C.g(Setting("x")))
