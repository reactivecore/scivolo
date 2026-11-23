package importedaliases

object Scanners {
  type Offset = Int
  type Token = Int

  abstract class ScannerCommon {
    val startFrom: Offset
    var token: Token = 0
  }
}
