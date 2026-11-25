scalaVersion := "3.9.0"

scalacOptions ++= Seq("-new-syntax", "-rewrite")

semanticdbEnabled := true

enablePlugins(ScivoloPlugin)
