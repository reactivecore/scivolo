scalaVersion := "3.9.0"

enablePlugins(ScivoloPlugin)

lazy val checkTwice = taskKey[Unit]("Checks that the program saw the changed body")

checkTwice := {
  val twice = IO.read(file("target/twice.txt"))
  assert(twice == "4", s"B.twice is $twice")
}
