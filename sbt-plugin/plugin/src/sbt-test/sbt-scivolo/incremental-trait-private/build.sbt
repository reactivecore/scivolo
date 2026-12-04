scalaVersion := "3.9.0"

enablePlugins(ScivoloPlugin)

// The class directories at sbt 1's paths, in sbt 2 too.
Compile / classDirectory := baseDirectory.value / "target/scala-3.9.0/classes"
Test / classDirectory    := baseDirectory.value / "target/scala-3.9.0/test-classes"

lazy val checkSum = taskKey[Unit]("Checks that the program saw the changed trait")

checkSum := {
  val sum = IO.read(file("target/sum.txt"))
  assert(sum == "3", s"C.sum is $sum")
}
