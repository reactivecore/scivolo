import java.lang.annotation.Documented
import scala.annotation.meta.{field, getter, setter}

trait Annotated {
  @Deprecated def m(@Deprecated @Documented x: Int, y: Int): Int = x + y
  @Documented @Deprecated def n: Int = 1
  @(Deprecated @getter) @Documented val v: Int = 2
  @Deprecated val w: Int = 3
  @(Deprecated @field) val f: Int = 5
  @(Deprecated @setter) @Documented var s: Int = 4
}
