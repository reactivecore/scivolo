scalaVersion := "3.9.0"

scalacOptions ++= Seq("-new-syntax", "-rewrite")

semanticdbEnabled := true
Compile / semanticdbTargetRoot := baseDirectory.value / "target/meta"

libraryDependencies ++= Seq(
  "org.scalameta" %% "munit" % "1.0.4" % Test,
  "org.scalatest" %% "scalatest" % "3.2.20" % Test,
  "com.github.sbt" % "junit-interface" % "0.13.3" % Test
)

enablePlugins(ScivoloPlugin)

// The class directories at sbt 1's paths, in sbt 2 too.
Compile / classDirectory := baseDirectory.value / "target/scala-3.9.0/classes"
Test / classDirectory    := baseDirectory.value / "target/scala-3.9.0/test-classes"
