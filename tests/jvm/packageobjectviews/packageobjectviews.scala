package tapirlike {
  import scala.language.implicitConversions

  trait Input[T] {
    def show: String
    def /(other: Input[?]): Input[Unit] = Seq(this, other)
  }
  final case class FixedPath(s: String) extends Input[Unit] { def show = s }
  final case class Seq(a: Input[?], b: Input[?]) extends Input[Unit] { def show = s"${a.show}/${b.show}" }
  final case class StreamBody(s: String)

  trait Dsl {
    implicit def stringToPath(s: String): FixedPath = FixedPath(s)
    val paths: Input[Unit]                          = FixedPath("*")
  }

  final class Endpoint(val parts: List[String]) {
    def in[T](i: Input[T]): Endpoint = Endpoint(parts :+ i.show)
    def in(b: StreamBody): Endpoint  = Endpoint(parts :+ s"stream(${b.s})")
  }
}

package object tapirlike extends tapirlike.Dsl {
  val endpoint: tapirlike.Endpoint = tapirlike.Endpoint(Nil)
}

package lx { class X { class Foo; implicit val foo: Foo = new Foo } }
package ly { package object y extends lx.X }

package packageobjectviews {
  import tapirlike.*

  object Main {
    def main(args: Array[String]): Unit = {
      println(endpoint.in("").parts)
      println(endpoint.in("assets" / paths).parts)
      import ly.y.{Foo, foo}
      println(implicitly[Foo] eq ly.y.foo)
    }
  }
}
