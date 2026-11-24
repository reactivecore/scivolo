package p

abstract class Buf {
  private[p] type Elem
  private[p] type Self >: this.type <: Buf { type Elem = Buf.this.Elem }
  def get: Int
}

final class IntBuf(val n: Int) extends Buf {
  private[p] type Elem = Int
  private[p] type Self = IntBuf
  def get: Int = n
  def copy() = Gen[IntBuf](this).same(this)
  def cmp() = Gen[IntBuf](this).sorted((a, b) => a - b)
}

private[p] object Gen {
  def apply[B <: Buf](self: B): Gen[B] = new Gen(self)
}

private[p] final class Gen[B <: Buf](val self: B) extends AnyVal {
  import self._
  def same(b: Self): Self = b
  def sorted(f: (Elem, Elem) => Int): Int = 0
}
