import scala.scalajs.LinkingInfo
import scala.scalajs.LinkingInfo.{ESVersion, linkTimeIf}

object Jslinktimeif {
  def mode: String = linkTimeIf(LinkingInfo.productionMode) { "prod" } { "dev" }

  def main(args: Array[String]): Unit = {
    println(mode)
    val es = linkTimeIf[Int](LinkingInfo.esVersion >= ESVersion.ES2015 && !LinkingInfo.isWebAssembly)(1)(2)
    println(es)
    val any: Any = linkTimeIf[Any](LinkingInfo.esVersion < ESVersion.ES2015 || true)("yes")(0)
    println(any)
    linkTimeIf(LinkingInfo.productionMode == LinkingInfo.productionMode ^ false) {
      println("stat")
    } {
      println("other")
    }
    val n = linkTimeIf(!(LinkingInfo.esVersion != 0 & LinkingInfo.useECMAScript2015Semantics | false))(3)(4)
    println(n)
  }
}
