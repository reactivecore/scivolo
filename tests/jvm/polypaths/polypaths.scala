trait Types { trait W[T] { def name: String } }
trait Pk[T] extends Types { def writer: W[T] }
class P[T](val inner: Pk[T])
class NamedPk[T](n: String) extends Pk[T] { def writer: W[T] = new W[T] { def name = n } }

/** Results of polymorphic functions whose class is a member of a value of the type parameter's type. */
object polypaths {
  def show(s: List[Any]): String = s.map(_.asInstanceOf[Types#W[?]].name).mkString("+")
  inline def product[F <: Tuple](ps: => Tuple.Map[F, P]): String =
    show(ps.map([a] => (obj: a) => obj.asInstanceOf[P[a]].inner.writer).productIterator.toList)
  def size[F <: Tuple](ps: Tuple.Map[F, P]): Int = {
    val writers = ps.map([a] => (obj: a) => obj.asInstanceOf[P[a]].inner.writer)
    writers.size
  }
  def main(args: Array[String]): Unit = {
    val ps = (new P[Int](new NamedPk("i")), new P[String](new NamedPk("s")))
    println(product[(Int, String)](ps))
    println(size[(Int, String)](ps))
  }
}
