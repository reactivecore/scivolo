scalaVersion := "3.9.0"

enablePlugins(ScivoloPlugin)

// The class directories at sbt 1's paths, in sbt 2 too.
Compile / classDirectory := baseDirectory.value / "target/scala-3.9.0/classes"
Test / classDirectory    := baseDirectory.value / "target/scala-3.9.0/test-classes"

lazy val checkShout = inputKey[Unit]("Checks what the program wrote")

checkShout := {
  val expected = complete.DefaultParsers.spaceDelimited("<text>").parsed.mkString(" ")
  val shout = IO.read(file("target/shout.txt"))
  assert(shout == expected, s"Use wrote $shout")
}
