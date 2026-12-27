import lib.*
@main def polyresults(): Unit =
  println(named(new Sample(1).optional))
  val s: Sample[(Int, Option[Int])] = new Sample(1).both(new Sample(2).optional)
  println(s.value)
  println(new Sample(1).both(new Sample(2).optional).value._2.map(_ + 1))
