import tpd.*

class C:
  val m = new TreeMap {
    override def transform(x: Int) = x + 2
  }

object M extends TreeMap

object Trees:
  abstract class Instance { inst =>
    val cpy: TreeCopier
    abstract class TreeCopier
    abstract class TreeMap(val cpy: TreeCopier = inst.cpy):
      def transform(x: Int): Int = x
  }

object tpd extends Trees.Instance:
  override val cpy: TypedTreeCopier = TypedTreeCopier()
  class TypedTreeCopier extends TreeCopier
