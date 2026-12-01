object ViewWithoutMember {
  trait TC[F[_]]
  implicit val forOption: TC[Option] = new TC[Option] {}
  implicit val forList: TC[List] = new TC[List] {}

  final class Ops[F[_], A, B](f: A => F[B]) {
    def op: Int = 1
  }
  implicit def toOps[F[_]: TC, A, B](f: A => F[B]): Ops[F, A, B] = new Ops(f)

  def pair[A](last: Option[A]): (List[A], Option[A]) = List.empty -> last
}
