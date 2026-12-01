trait LORun { def run(): Unit }

object anonlocalobj {
  val r: LORun = new LORun {
    def run(): Unit = {
      class A
      object B
      println(classOf[A].getName)
      println(B.getClass.getName)
    }
  }
  def main(args: Array[String]): Unit = r.run()
}
