import scala.compiletime.testing.typeCheckErrors

object typevarmismatches {
  class Setter[A, B] {
    def andThen[C](o: Setter[B, C]): Setter[A, C] = new Setter
    def bounded[C <: AnyVal](o: Setter[B, C]): Setter[A, C] = new Setter
    def both[C, D](o: Setter[C, D]): Setter[C, D] = o
  }
  class Getter[A, B]
  val setter = new Setter[Int, Int]
  val getter = new Getter[Int, Int]

  def main(args: Array[String]): Unit = {
    typeCheckErrors("setter.andThen(getter)").foreach(e => println((e.message, e.column)))
    typeCheckErrors("setter.bounded(getter)").foreach(e => println((e.message, e.column)))
    typeCheckErrors("setter.both(getter)").foreach(e => println((e.message, e.column)))
  }
}
