trait Bundle {
  type Tag = List[String]
}

trait Tags {
  def tag(name: String): List[String] = List(name)
}

object Text extends Bundle {
  object all extends Bundle with Tags
}

import Text.all._
import Text.*

object WildcardAliasImports {
  def logo: Tag = tag("img")
  def main(args: Array[String]): Unit = println(logo)
}
