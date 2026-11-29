//> using options -language:experimental.modularity
import scala.language.experimental.modularity

object AppliedConstructorType {
  class C(tracked val x: Int)
  trait Base(tracked val ctx: Int)
  class Generic[A](tracked val a: A)

  val c: C(42) = C(42)
  val cs: List[C(1)] = List(C(1))
  def f(b: Base(1)): Int = b.ctx
  val g: Generic(compiletime.erasedValue[Int]) = Generic(42)

  class Person(val name: String, tracked val age: Int)
  val p: Person("Kasia", 27) = Person("Kasia", 27)
}
