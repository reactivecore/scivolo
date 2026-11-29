class Foo[A](run: A ?=> Int) {
  def foo[T](f: T ?=> Int = run) = ()
}

class Bar[T](action: Bar[T] ?=> String = (_: Bar[T]) ?=> "")
