//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.TypeHoles

object TypeHolesUse:
  val applied = TypeHoles.applied[Option]
  val localType = TypeHoles.localType(42)
