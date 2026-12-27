package lib
final class Sample[+A](val value: A)
trait Optional[-T, V] { def of(t: T): V }
object Optional {
  given [T] => Optional[T, Option[T]] { def of(t: T): Option[T] = Some(t) }
}
trait Named[T] { def name: String }
object Named {
  given [T] => Named[Option[T]] { def name = "option" }
}
extension [T](s: Sample[T])
  def optional[V](using o: Optional[T, V]): Sample[V] = new Sample(o.of(s.value))
def named[T](s: Sample[T])(using n: Named[T]): String = n.name + s.value
trait Seqr[-T, -V, R] { def of(t: T, v: V): R }
object Seqr { given [T, V] => Seqr[T, V, (T, V)] { def of(t: T, v: V) = (t, v) } }
extension [T](s: Sample[T])
  def both[V, R](o: Sample[V])(using q: Seqr[T, V, R]): Sample[R] = new Sample(q.of(s.value, o.value))
