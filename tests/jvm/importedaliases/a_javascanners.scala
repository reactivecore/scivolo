package importedaliases

import Scanners.*
import JavaTokens.*

object JavaScanners {
  class JavaScanner(override val startFrom: Offset = 0) extends ScannerCommon {
    def toToken(idx: Int): Token = if (idx >= 0 && idx <= lastKeywordStart) idx + startFrom else IDENTIFIER
  }
}

object importedaliases {
  def main(args: Array[String]): Unit = {
    val s = new JavaScanners.JavaScanner(1)
    println(s.toToken(2))
    println(s.toToken(200))
  }
}
