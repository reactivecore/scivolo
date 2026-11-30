trait Join[P, S] { type Out }
object Join {
  type Aux[P, S, O] = Join[P, S] { type Out = O }
  implicit def one[T]: Aux[Tuple1[T], Unit, Tuple1[T]] = new Join[Tuple1[T], Unit] { type Out = Tuple1[T] }
}

trait Concat[T, U] { type Out; def name: String }
object Concat extends Low {
  type Aux[T, U, O] = Concat[T, U] { type Out = O }
  implicit def tuples[T, U, O](implicit j: Join.Aux[T, U, O]): Aux[T, U, O] =
    new Concat[T, U] { type Out = O; def name = "tuples" }
}
trait Low {
  implicit def single[T, O](implicit j: Join.Aux[Tuple1[T], Unit, O]): Concat.Aux[T, Unit, O] =
    new Concat[T, Unit] { type Out = O; def name = "single" }
}

class In[T](val name: String) {
  def and[U, TU](o: In[U])(implicit c: Concat.Aux[T, U, TU]): In[TU] = new In[TU](c.name)
}

def h[A](a: In[A], b: In[Unit]) = a.and(b)
