trait ThreeCompat[+O] { self: Three[O] =>
  override def map[O2](f: O => O2): IndexedSeq[O2] = new Three(items.map(f))
}

final class Three[+O](val items: Vector[O]) extends IndexedSeq[O] with ThreeCompat[O] {
  def apply(i: Int): O = items(i)
  def length: Int = items.length
}
