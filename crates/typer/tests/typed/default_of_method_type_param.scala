case class Ex[+T](value: T, name: Option[String]) {
  def copy[TT](value: TT = this.value, name: Option[String] = this.name): Ex[TT] = Ex(value, name)
}

case class One[T](value: T) {
  def copy[TT](value: TT = 1): One[TT] = One(value)
}

class Plain[A](a: A) {
  def copy[B](x: B = a): Plain[B] = Plain(x)
}

def mkList[T](value: T = 1): List[T] = List(value)
