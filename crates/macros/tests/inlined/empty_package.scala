//> using options --fresh -classpath tests/macros/lib/macros.jar

object EmptyPackage:
  val a = EmptyPackageMacros.boxed(3)
