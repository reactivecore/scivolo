package fix

import scala.annotation.meta.getter

trait V {
  @volatile var a: Int = 1
  @(volatile @getter) var b: Int = 2
  var c: Int = 3
}
