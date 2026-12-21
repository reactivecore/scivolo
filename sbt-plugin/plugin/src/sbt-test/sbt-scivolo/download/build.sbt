scalaVersion := "3.9.0"

enablePlugins(ScivoloPlugin)

ThisBuild / scivoloHome := None

lazy val checkVersion = inputKey[Unit]("Checks that scivoloVersion is the plugin's version")
checkVersion := {
  val expected = sys.props("plugin.version")
  assert(scivoloVersion.value == expected, s"scivoloVersion ${scivoloVersion.value}, not $expected")
}

lazy val checkDownloaded = inputKey[Unit]("Checks that scivoloDistribution is the downloaded release: VERSION")
checkDownloaded := {
  val Seq(version) = complete.Parsers.spaceDelimited("<version>").parsed
  val dist         = scivoloDistribution.value
  assert(dist.getName.startsWith(s"scivolo-$version-"), s"$dist is not release $version")
  assert((dist / "bin" / "scivolo-jvm").isFile, s"$dist has no bin/scivolo-jvm")
}
