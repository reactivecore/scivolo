//> using scala 3.9.0
trait Is[A]
object Is:
  given derived[A]: Is[A] = new Is[A] {}

trait Codec[T]
object Codec:
  given union[T](using Is[T]): Codec[T] = new Codec[T] {}

object singletonunionimplicit:
  def main(args: Array[String]): Unit =
    val c: Codec["A" | "B"] = Codec.union
    println(c != null)
    println(summon[Codec["A" | "B" | "C"]] != null)
