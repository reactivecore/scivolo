class Inv[A](val a: A) { def put(x: A): Inv[A] = Inv(x) }

def after[T](x: Inv[T] & Inv[Int]): Int = x.put(x.a).a
def id[T](x: Inv[T] & Inv[Int]) = x
def put[T](x: Inv[T] & Inv[Int]) = x.put(x.a)
def either[T](x: Inv[T] | Inv[Int]) = x.a
val same = id[Int](Inv(1))
val merged = put[Int](Inv(1))
