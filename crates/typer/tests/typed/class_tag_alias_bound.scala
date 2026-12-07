import scala.reflect.ClassTag

object ClassTagAliasBound {
  type Str = String
  class Buf[A]:
    def toArr[B >: A: ClassTag]: Array[B] = ???
    def toArrNoTag[B >: A]: Array[B] = ???
    def same[B >: A]: Buf[B] = ???
  class Inv[B]
  def mk[B]: Inv[B] = ???
  def mkLower[B >: Str]: Inv[B] = ???

  def onlyUpper: Inv[Str] = mk
  def lowerDeclared: Inv[Str] = mkLower
  def tagged(b: Buf[Str]): Array[Str] = b.toArr
  def untagged(b: Buf[Str]): Array[Str] = b.toArrNoTag
  def invariant(b: Buf[Str]): Buf[Str] = b.same

  class Ctx
  type Element = Ctx ?=> String
  type Plain = Ctx => Str
  def contextual(b: Buf[Element]): Array[Element] = b.toArr
  def plain(b: Buf[Plain]): Array[Plain] = b.toArr
}
