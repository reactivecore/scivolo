trait LORun { def run(): Unit }

object anonlocalobj {
  val r: LORun = new LORun {
    def run(): Unit = {
      class A
      object B
      println(classOf[A].getName.split('.').last)
      println(B.getClass.getName.split('.').last)
    }
  }
  def main(args: Array[String]): Unit = r.run()
}
