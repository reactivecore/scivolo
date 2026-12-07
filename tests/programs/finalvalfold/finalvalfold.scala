object Opq {
  println("init Opq")
  opaque type O = String
  final val k = classOf[O]
  final val n = 3
  final val s = classOf[String]
  final val ko: Class[O] = classOf[O]
  def inside: String = k.getName
}

object Pl {
  println("init Pl")
  final val k = classOf[String]
  class In
  final val ki = classOf[In]
}

object finalvalfold {
  def main(args: Array[String]): Unit = {
    println("start")
    println(Opq.n)
    println(Opq.s.getName)
    println(Pl.k.getName)
    println(Opq.k.getName)
    println(Opq.ko.getName)
    println(Opq.inside)
    println(Pl.ki.getName)
  }
}
