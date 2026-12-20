type Pure[A] <: Nothing

class Stream[+F[_], +O](val items: List[O]) {
  def take(n: Int): Stream[F, O] = new Stream(items.take(n))
}

object Stream {
  val empty: Stream[Pure, Nothing] = new Stream(Nil)
  def apply[F[x] >: Pure[x], O](os: O*): Stream[F, O] = new Stream(os.toList)
}

trait Align[F[_]] {
  def align[A, B](fa: F[A], fb: F[B]): F[(Option[A], Option[B])]
}

object Align {
  implicit def forStream[F[_]]: Align[[x] =>> Stream[F, x]] = new Align[[x] =>> Stream[F, x]] {
    def align[A, B](fa: Stream[F, A], fb: Stream[F, B]): Stream[F, (Option[A], Option[B])] =
      new Stream(fa.items.map(Option(_)).zipAll(fb.items.map(Option(_)), None, None))
  }
}

implicit class AlignOps[F[_], A](fa: F[A])(implicit F: Align[F]) {
  def align[B](fb: F[B]): F[(Option[A], Option[B])] = F.align(fa, fb)
}

@main def nothingconstructors(): Unit = {
  val empty = Stream.empty
  val s = Stream("A", "B", "C")
  println(s.align(empty).take(2).items)
}
