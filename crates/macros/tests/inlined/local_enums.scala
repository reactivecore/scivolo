//> using options --fresh -classpath tests/macros/lib/macros.jar

object LocalEnumPaths:
  val a = macrolib.ForwardEnums.path("a.0.f().b")
