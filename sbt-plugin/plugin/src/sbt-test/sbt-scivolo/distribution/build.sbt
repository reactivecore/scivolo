scalaVersion := "3.9.0"

enablePlugins(ScivoloPlugin)

scivoloHome := Some(baseDirectory.value / "dist")

lazy val stampOption = Def.task {
  (Compile / compile / scalacOptions).value.find(_.startsWith("--scivolo-stamp=")).get
}

lazy val recordStamp = inputKey[Unit]("Writes the option --scivolo-stamp to target/stamp")
recordStamp := IO.write(target.value / "stamp", stampOption.value)

lazy val checkOption = inputKey[Unit]("Checks that the option --scivolo-NAME gives the value: NAME VALUE")
checkOption := {
  val Seq(name, value) = complete.Parsers.spaceDelimited("<name> <value>").parsed
  val expected = s"--scivolo-$name=$value"
  val options  = (Compile / compile / scalacOptions).value
  assert(options.contains(expected), s"$expected missing from $options")
}

lazy val checkStampChanged = inputKey[Unit]("Checks that the option --scivolo-stamp differs from target/stamp")
checkStampChanged := {
  val recorded = IO.read(target.value / "stamp")
  assert(stampOption.value != recorded, s"unchanged: $recorded")
}
