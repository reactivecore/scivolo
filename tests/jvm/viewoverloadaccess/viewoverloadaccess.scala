import scala.language.implicitConversions

class Ref
final class Askable(val ref: Ref) extends AnyVal:
  protected def ?(message: Any)(implicit timeout: Int): String = "protected"
  def ?(message: Any)(implicit timeout: Int, sender: Ref = null): String = s"public $message $timeout"

class Ops(val ref: Ref):
  private def tell(message: String): String = "private"
  def tell(message: Any): String = s"tell $message"
  protected def size: Int = 1
  protected def named(n: Int): String = "protected"
  def named(n: Int, other: Int = 2): String = s"named $n $other"

class Sub(ref: Ref) extends Ops(ref):
  def viaThis: String = named(1)

object Main:
  implicit def ask(ref: Ref): Askable = new Askable(ref)
  implicit def ops(ref: Ref): Ops = new Ops(ref)
  extension (r: Ref) def size: String = "extension"
  def main(args: Array[String]): Unit =
    implicit val timeout: Int = 3
    println(new Ref ? "msg")
    println((new Ref).?("msg"))
    println((new Ref).tell("a"))
    println((new Ref).named(1))
    println((new Ref).size)
    println(new Sub(new Ref).viaThis)
