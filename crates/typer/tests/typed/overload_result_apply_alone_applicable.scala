object OverloadResultApply {
  trait H {
    def update(bytes: Array[Byte]): Int
    def update: List[Byte] => List[Byte] = _.reverse
    def observe(source: List[Byte]): List[Byte] = update(source)
  }
}
