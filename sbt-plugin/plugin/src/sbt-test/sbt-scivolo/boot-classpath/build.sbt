scalaVersion := "3.9.0"

enablePlugins(ScivoloPlugin)

// The class path options of sbt 1.9, which passes the Scala library in `-bootclasspath`.
classpathOptions := xsbti.compile.ClasspathOptions.of(true, false, false, true, true)
