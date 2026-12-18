// No enablePlugins(ScivoloPlugin): the plugin turns itself on.
lazy val scivolo = project.settings(scalaVersion := "3.9.0", checks)
lazy val scala2  = project.settings(scalaVersion := "2.13.18", checks)
lazy val dotty   = project.settings(scalaVersion := "3.9.0", checks).disablePlugins(ScivoloPlugin)
lazy val native  = project.settings(scalaVersion := "3.9.0", checks).enablePlugins(ScalaNativePlugin)
lazy val nativejunit =
  project.settings(scalaVersion := "3.9.0", checks).enablePlugins(ScalaNativePlugin, ScalaNativeJUnitPlugin)
// A compiler plugin of the build's own settings, which come after those of every auto plugin.
lazy val nativeplugin = project
  .settings(scalaVersion := "3.9.0", checks)
  .settings(
    libraryDependencies ++= (nativejunit / libraryDependencies).value
      .filter(_.name == "junit-plugin")
      .map(_.withConfigurations(Some("plugin->default(compile)")))
  )
  .enablePlugins(ScalaNativePlugin)

lazy val checkCompiledByScivolo = inputKey[Unit](
  "Checks that Scivolo compiled the project (`true`) or did not (`false`): its option and its retrieved bridge"
)

lazy val checkNir = taskKey[Unit]("Checks that the main classes have their NIR")

lazy val checks = Seq(
  checkCompiledByScivolo := {
    val expected = Def.spaceDelimited().parsed.head.toBoolean
    val options = (Compile / compile / scalacOptions).value
    assert(options.exists(_.startsWith("--scivolo-stamp=")) == expected, options.mkString(" "))
    val bridge = target.value / "scivolo-bridge"
    assert(bridge.exists == expected, s"$bridge exists: ${bridge.exists}")
  },
  checkNir := {
    val classes = (Compile / classDirectory).value
    assert((classes ** "*.nir").get().nonEmpty, s"no NIR in $classes")
  }
)
