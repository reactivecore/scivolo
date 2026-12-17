import eu.timepit.refined.api.Refined
import eu.timepit.refined.collection.MinSize
import org.scalatest.Assertions.assert
import sttp.tapir.Schema
import sttp.tapir.codec.refined.*

object RefinedMain:
  def main(args: Array[String]): Unit =
    println(assert(!implicitly[Schema[List[Int] Refined MinSize[3]]].isOptional))
