scalaVersion := "3.9.0"

scalacOptions ++= Seq("-new-syntax", "-rewrite")

semanticdbEnabled := true

libraryDependencies ++= Seq(
  "org.scalameta" %% "munit" % "1.0.4" % Test,
  "org.scalatest" %% "scalatest" % "3.2.20" % Test,
  "com.github.sbt" % "junit-interface" % "0.13.3" % Test
)

enablePlugins(ScivoloPlugin)
