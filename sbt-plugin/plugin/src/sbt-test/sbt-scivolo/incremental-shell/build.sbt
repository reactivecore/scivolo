scalaVersion := "3.9.0"

enablePlugins(ScivoloPlugin)

incOptions := incOptions.value.withUseOptimizedSealed(true)
