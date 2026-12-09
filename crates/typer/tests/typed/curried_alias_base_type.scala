object CurriedAliasBaseType {
  trait Trivial[A]
  type Cat[C[_[_[_], _[_, _]]]] = [A, B] =>> C[({ type l[c0[_], c1[_, _]] = c1[A, B] })#l]
  type Scal[f[_[_], _[_, _]]] = f[Trivial, Function1]
  def andThen[A, B, C](ab: Cat[Scal][A, B], bc: Cat[Scal][B, C]): Cat[Scal][A, C] = ab.andThen(bc)
}
