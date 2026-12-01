package object pp {
  type Pure[A] <: Nothing
}

package pp {
  import scala.util.NotGiven

  final class St[+F[_], +O](val items: List[O]) {
    def flatMap[F2[x] >: F[x], O2](f: O => St[F2, O2])(implicit ev: NotGiven[O <:< Nothing]): St[F2, O2] =
      new St(items.flatMap(o => f(o).items))
  }
  object St {
    def emits[F[x] >: Pure[x], O](os: scala.collection.Seq[O]): St[F, O] = new St(os.toList)
  }
}
