import scala.annotation.targetName
trait P[T] { def parse1(t: String): T }
object overloadcycle {
  class ReadAs(r: String) {
    def apply(f: String => Unit) = and[Unit](f)
    def apply(f: (String, String) => Unit) = and[Unit](f)
    def apply(f: (String, String, String) => Unit) = and[Unit](f)
    @targetName("applySeq")
    def apply(f: Seq[String] => Unit) = and[Unit](f)

    trait ReadAsParser[T] extends P[T] {
      def parse(text: String) = trye((text, parse1(text)))
      def parse1(t: String): T
    }
    def trye[X](x: => X): X = x
    def and[T](f: String => T) = new ReadAsParser[T] { def parse1(t: String) = f(t) }
    def and[T](f: (String, String) => T) = new ReadAsParser[T] { def parse1(t: String) = f.tupled((t, t)) }
    def and[T](f: (String, String, String) => T) = new ReadAsParser[T] { def parse1(t: String) = f.tupled((t, t, t)) }
    @targetName("andSeq")
    def and[T](f: Seq[String] => T) = new ReadAsParser[T] { def parse1(t: String) = f(Seq(t)) }
  }
  def main(args: Array[String]): Unit = {
    new ReadAs("r").apply((s: String) => println(s)).parse("a")
    new ReadAs("r").apply((s: String, t: String) => println(s + t)).parse("b")
  }
}
