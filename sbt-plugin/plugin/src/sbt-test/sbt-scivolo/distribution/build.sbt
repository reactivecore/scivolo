scalaVersion := "3.9.0"

enablePlugins(ScivoloPlugin)

scivoloHome := Some(baseDirectory.value / "dist")

lazy val stampOption = Def.task {
  (Compile / compile / scalacOptions).value.find(_.startsWith("--scivolo-stamp=")).get
}

lazy val recordStamp = inputKey[Unit]("Writes the option --scivolo-stamp to target/stamp")
recordStamp := IO.write(target.value / "stamp", stampOption.value)

lazy val checkThreads = inputKey[Unit]("Checks that the option --scivolo-threads gives the argument")
checkThreads := {
  val expected = s"--scivolo-threads=${complete.Parsers.spaceDelimited("<threads>").parsed.head}"
  val options  = (Compile / compile / scalacOptions).value
  assert(options.contains(expected), s"$expected missing from $options")
}

lazy val checkStampChanged = inputKey[Unit]("Checks that the option --scivolo-stamp differs from target/stamp")
checkStampChanged := {
  val recorded = IO.read(target.value / "stamp")
  assert(stampOption.value != recorded, s"unchanged: $recorded")
}
