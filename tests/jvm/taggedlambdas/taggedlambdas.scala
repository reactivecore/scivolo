trait Tag[+U]
type @@[+T, +U] = T & Tag[U]
extension [T](t: T) def taggedWith[U]: T @@ U = t.asInstanceOf[T @@ U]

trait Schema[T]:
  def map[TT](f: T => Option[TT])(g: TT => T): Schema[TT] = new Schema[TT] {}

object taggedlambdas:
  def tagged[T](s: Schema[List[T]]): Schema[List[T] @@ Int] =
    s.map(l => Some(l.taggedWith[Int]))(l => l)
  def main(args: Array[String]): Unit =
    println(tagged(new Schema[List[Int]] {}) != null)
