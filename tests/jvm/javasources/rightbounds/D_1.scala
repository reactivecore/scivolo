class A
class B extends A

class D[T >: B](v: T) {
  def getV(): T = v
}
