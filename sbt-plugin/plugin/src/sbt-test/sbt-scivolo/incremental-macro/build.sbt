scalaVersion := "3.9.0"

enablePlugins(ScivoloPlugin)

lazy val checkShout = inputKey[Unit]("Checks what the program wrote")

checkShout := {
  val expected = complete.DefaultParsers.spaceDelimited("<text>").parsed.mkString(" ")
  val shout = IO.read(file("target/shout.txt"))
  assert(shout == expected, s"Use wrote $shout")
}
