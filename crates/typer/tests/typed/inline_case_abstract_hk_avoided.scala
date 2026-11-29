// An inline match case whose type applies an abstract higher-kinded type to a type its pattern
// binds: avoided to `Any`, then typed as the expected type.
import scala.compiletime.constValue
import scala.compiletime.ops.any.ToString

transparent inline def str(inline x: Int | Boolean): String = inline x match
  case s: (t & Int) => constValue[ToString[t]]
  case _ => ""

val one = str(1)
