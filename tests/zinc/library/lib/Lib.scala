package lib

class Helper:
  def help: Int = 1

class Target
type Alias = Target

object Inl:
  inline def call: Int = Helper().help
  inline def summoned[T]: T = scala.compiletime.summonInline[T]

trait Codec[T]:
  def code: Int

object Codec:
  given Codec[Int] with
    def code: Int = 1

case class Wrapped(i: Int)
object Wrapped:
  given Conversion[Int, Wrapped] = Wrapped(_)
