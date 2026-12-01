trait SelfObjectP { self: SelfObjectO.type =>
  def f[A, C](c: C): Builder[A, C] = make(Builder.g(c))

  trait BP { self: SelfObjectO.Builder.type =>
    def g[A, C](c: C): Builder[A, C] = new Builder[A, C] {}
  }
}

object SelfObjectO extends SelfObjectP {
  def make[A, X](nb: => Builder[A, X]): Builder[A, X] = nb
  trait Builder[-A, +X]
  object Builder extends BP
}
