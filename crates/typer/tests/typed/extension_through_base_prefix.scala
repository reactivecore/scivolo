import scala.annotation.targetName

trait Task[A]

trait Syntax:
  extension [A1](inline in: Task[A1]) inline def value: A1 = ???

trait Init:
  sealed trait Initialize[A1]
  trait Keyed[A1] extends Initialize[A1]

object Def extends Syntax with Init:
  extension [A1](inline in: Initialize[A1]) inline def value: A1 = ???
  extension [A1](inline in: Initialize[Task[A1]])
    @targetName("valueIA1")
    inline def value: A1 = ???

abstract class SettingKey[A1] extends Def.Keyed[A1]

object Outer:
  class Inner
  object Inner
  extension (i: Inner) def twice: Int = 2

class Sub extends Outer.Inner

object Test:
  val version: SettingKey[String] = null
  def a: String = version.value
  def b(k: Def.Initialize[Task[Int]]): Int = k.value
  def c: Int = (new Sub).twice
