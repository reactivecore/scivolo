trait B {
  type Y
  val y1, y2: Y
  var v1, v2: Int
}

object Test {
  val b = new B {
    type Y = Any
    val y1 = 1
    val y2 = "hello"
    var v1 = 1
    var v2 = 2
  }
}
