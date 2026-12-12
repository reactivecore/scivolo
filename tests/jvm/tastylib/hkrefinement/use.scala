object Use {
  val w = Nest.w
  def main(args: Array[String]): Unit = println(Nest.r(7, new { type F[K] = List[K] }))
}
