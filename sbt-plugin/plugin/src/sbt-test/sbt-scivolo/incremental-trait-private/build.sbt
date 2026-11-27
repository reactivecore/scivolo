scalaVersion := "3.9.0"

enablePlugins(ScivoloPlugin)

lazy val checkSum = taskKey[Unit]("Checks that the program saw the changed trait")

checkSum := {
  val sum = IO.read(file("target/sum.txt"))
  assert(sum == "3", s"C.sum is $sum")
}
