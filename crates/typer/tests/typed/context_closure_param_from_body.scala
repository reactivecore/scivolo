class C[A](run: A ?=> Int, two: (A, String) ?=> Int) {
  def wild[T](f: T ?=> Int = run) = ()
  def wild2[T, U](f: (T, U) ?=> Int = two) = ()
  def known(f: A ?=> Int = run) = ()
}
