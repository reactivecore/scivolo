//> using options -Yexplicit-nulls
class ObjectCloneNulls extends Cloneable {
  def copy() = clone()
  def lock(o: Object) = o.synchronized(o)
  def same(o: Object) = o eq this
}
