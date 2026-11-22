trait Writable { def writeTo(out: StringBuilder): Unit }
trait Source { def handle(): Writable }

object Locallambdas {
  def generator[T](a: List[T])(implicit f: T => Writable): Source = {
    val f0 = f
    new Source {
      def handle() = new Writable {
        def writeTo(out: StringBuilder) = {
          for (x <- a) f0(x).writeTo(out)
        }
      }
    }
  }

  def nested(k: Int) = {
    class C {
      def g = {
        class D { def h = List(1, 2).flatMap(y => List(y).map(_ + k)) }
        new D().h
      }
    }
    new C().g
  }

  def main(args: Array[String]): Unit = {
    implicit val show: Int => Writable = i => new Writable { def writeTo(out: StringBuilder) = out.append(i) }
    val out = new StringBuilder
    generator(List(1, 2, 3)).handle().writeTo(out)
    println(out)
    println(nested(10))
  }
}
