class P[A, B](val a: A, val b: B)

def first[T](x: P[T, ?] & P[Int, Int]) = x.a
def second[T](x: P[T, ?] & P[Int, Int]) = x.b
def apart(x: P[Int, ?] & P[String, Int]) = x.a
def either(x: P[Int, ?] | P[String, Int]) = x.a
