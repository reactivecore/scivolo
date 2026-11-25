scalaVersion := "3.9.0"

scalacOptions ++= Seq("-new-syntax", "-rewrite")

semanticdbEnabled := true

libraryDependencies += "org.scalameta" %% "munit" % "1.0.4" % Test

enablePlugins(ScivoloPlugin)
