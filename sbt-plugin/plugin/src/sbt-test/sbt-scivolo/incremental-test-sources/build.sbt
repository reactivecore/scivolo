scalaVersion := "3.9.0"

incOptions ~= (_.withRecompileAllFraction(1.0))

enablePlugins(ScivoloPlugin)

// The class directories at sbt 1's paths, in sbt 2 too.
Compile / classDirectory := baseDirectory.value / "target/scala-3.9.0/classes"
Test / classDirectory    := baseDirectory.value / "target/scala-3.9.0/test-classes"
