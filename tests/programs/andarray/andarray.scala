def sub[A, B >: A]: Unit = ()

@main def andarray(): Unit =
  sub[Array[Int] & Array[? <: Object], Array[Int]]
  sub[Array[? <: Object] & Array[Int], Array[Int] & Array[? <: Object]]
  sub[Array[? >: Int <: Int & Object], Array[Int]]
  println("ok")
