object Opq {
  opaque type O = String
  inline def inl: Class[?] = classOf[O]
}

object opaqueclassofinline {
  def main(args: Array[String]): Unit = {
    println(Opq.inl.getName)
    println(Opq.inl == classOf[String])
  }
}
