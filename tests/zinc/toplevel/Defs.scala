package p

class Base
trait Mixin
class Dep

package object po:
  def fromPackageObject: Dep = Dep()
  type PoAlias = Dep

object Outer:
  class Nested extends Base
  object Deep:
    class Deeper
