scalaVersion := "3.9.0"

incOptions := incOptions.value.withRecompileAllFraction(1.0)

enablePlugins(ScivoloPlugin)
