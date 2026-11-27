//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.TypeHoles

object TypeHolesUse:
  val applied = TypeHoles.applied[Option]
  val localType = TypeHoles.localType(42)
  val pathType = TypeHoles.pathType(42)
  val aliasedPathType = TypeHoles.aliasedPathType(42)
