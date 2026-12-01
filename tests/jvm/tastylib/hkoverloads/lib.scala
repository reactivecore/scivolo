object Each {
  def each[E, C[_]](xs: C[E])(fun: E => Unit): String = "seq"
  def each[K, V, M[k, v] <: collection.Map[k, v]](xs: M[K, V])(fun: ((K, V)) => Unit): String = "map"
  def each(xs: String)(fun: Char => Unit): String = "string"
}
