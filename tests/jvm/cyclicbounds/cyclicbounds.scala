// Objects extending a class applied to their companion class, defined after them, whose bounds are
// checked once all classes are completed, as Pekko's `object ActorRefResolver`.
object Resolver extends ExtensionId[Resolver]:
  override def createExtension(system: Sys): Resolver = new ResolverImpl(system)

abstract class Resolver extends Middle:
  def resolve(s: String): String

object Made:
  val made: ExtensionId[Later] = new ExtensionId[Later] { def createExtension(system: Sys) = new Later }

class Later extends Middle

object Explicit:
  def id[T <: Extension](t: T): T = t
  def later: String = id[Last](new Last).toString

class Last extends Middle:
  override def toString: String = "last"

trait Middle extends Extension

class ResolverImpl(system: Sys) extends Resolver:
  def resolve(s: String): String = system.name + s

trait Extension

abstract class ExtensionId[T <: Extension]:
  def createExtension(system: Sys): T
  def apply(system: Sys): T = system.extension(this)

class Sys(val name: String):
  def extension[T <: Extension](id: ExtensionId[T]): T = id.createExtension(this)

object Main:
  def main(args: Array[String]): Unit =
    println(Resolver(new Sys("a")).resolve("b"))
    println(Made.made(new Sys("a")).isInstanceOf[Later])
    println(Explicit.later)
