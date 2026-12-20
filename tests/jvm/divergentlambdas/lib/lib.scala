package layers

class Box[A]
class Wrap[F[_], A]
type Wrapped[F[_], A] = Wrap[F, A]
class Tagged[T[_[_], _]]

trait Show[A]:
  def show: String
object Show:
  given tagged[T[_[_], _]]: Show[Tagged[T]] with
    def show = "tagged"
  given boxed[A](using s: Show[A]): Show[Box[A]] with
    def show = s"box ${s.show}"
