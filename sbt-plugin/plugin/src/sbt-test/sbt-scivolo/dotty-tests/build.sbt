scalaVersion := "3.9.0"

libraryDependencies += "org.scalameta" %% "munit" % "1.0.4" % Test

enablePlugins(ScivoloPlugin)

scivoloTest := false
