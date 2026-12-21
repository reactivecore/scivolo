package completing

object Completing {
  def main(args: Array[String]): Unit = {
    println((new J1().in(), new J1().again))
    println((new J2().deep(), new J2().again))
    println((new J3().in(), new J3().again))
  }
}
