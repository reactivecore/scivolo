// An annotated object its own file imports the members of, beside later wildcard imports whose
// paths start at an imported package, needed first for the parents of another object, as in
// Pekko's `Remoting`.
package first {
  class First:
    def provider = a.b.Ids.create
}

package a.b {
  import scala.annotation.nowarn

  import a.b
  import b.Manager._
  import b.transport._

  object Ids extends Creator[Provider]:
    def create: Provider = new Provider

  class Uses(val provider: Provider):
    def listen: Any = Listen(1)

  @nowarn("msg=deprecated")
  object Manager:
    final case class Listen(n: Int)

  class Provider:
    def handle: Handle = new Handle(2)
}

package a.b.transport {
  trait Creator[T]:
    def create: T
  class Handle(val n: Int)
}

object Main:
  def main(args: Array[String]): Unit =
    val uses = new a.b.Uses((new first.First).provider)
    println(uses.listen)
    println(uses.provider.handle.n)
