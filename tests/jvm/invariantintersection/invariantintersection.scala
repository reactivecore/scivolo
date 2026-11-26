class Inv[A](val a: A) { def put(x: A): Inv[A] = Inv(x) }

def after[T](x: Inv[T] & Inv[Int]): Int = x.put(x.a).a

def either[T](x: Inv[T] | Inv[Int]) = x.a

@main def invariantintersection =
  println(after[Int](Inv(3)))
  println(either[String](Inv("s")))
