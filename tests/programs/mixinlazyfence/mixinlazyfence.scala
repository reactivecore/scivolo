trait Props {
  val category: String = "library"
  lazy val loaded: String = category + " props"
}

object mixinlazyfence extends Props {
  val version = new String("3.9.0")

  def main(args: Array[String]): Unit = println(s"$loaded $version")
}
