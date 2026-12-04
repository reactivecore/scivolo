class A

class D[T >: A](v: T) {
  def getV(): T = v
}

class C[T <: Comparable[T]]
