trait KeyW[T] { def key(t: T): String }
object KeyW {
  implicit def anyValKeyW[T <: AnyVal]: KeyW[T] = new KeyW[T] { def key(t: T) = t.toString }
}

trait W[A] { def w(a: A): String }

trait Low {
  implicit def iterableW[A, I](implicit ev: I <:< Iterable[A], wa: W[A]): W[I] =
    new W[I] { def w(as: I) = ev(as).map(a => wa.w(a)).mkString("[", ",", "]") }
}

object W extends Low {
  implicit val stringW: W[String] = new W[String] { def w(s: String) = "\"" + s + "\"" }
  implicit val intW: W[Int] = new W[Int] { def w(i: Int) = i.toString }
  implicit def tupleW[A, B](implicit a: W[A], b: W[B]): W[(A, B)] =
    new W[(A, B)] { def w(t: (A, B)) = "[" + a.w(t._1) + "," + b.w(t._2) + "]" }
  implicit def keyMapW[K: KeyW, V: W, M[K, V] <: scala.collection.Map[K, V]]: W[M[K, V]] =
    new W[M[K, V]] {
      def w(m: M[K, V]) =
        m.toSeq.map((k, v) => "\"" + summon[KeyW[K]].key(k) + "\":" + summon[W[V]].w(v)).mkString("{", ",", "}")
    }
}

object KeyMap {
  def toJson[T](o: T)(implicit tjs: W[T]): String = tjs.w(o)
}

object Opaques {
  opaque type Pairs[K, V] <: Map[K, V] = Map[K, V]
  def pairs[K, V](m: Map[K, V]): Pairs[K, V] = m
}

trait Shadow[K] {
  type F[K] = List[K]
  def wrap(k: K): F[String] = List(k.toString)
}
