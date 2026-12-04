scalaVersion := "3.9.0"

enablePlugins(ScivoloPlugin)

// The class directories at sbt 1's paths, in sbt 2 too.
Compile / classDirectory := baseDirectory.value / "target/scala-3.9.0/classes"
Test / classDirectory    := baseDirectory.value / "target/scala-3.9.0/test-classes"

lazy val checkTwice = taskKey[Unit]("Checks that the program saw the changed body")

checkTwice := {
  val twice = IO.read(file("target/twice.txt"))
  assert(twice == "4", s"B.twice is $twice")
}
