class Untyped
abstract class Tree[-T >: Untyped] { type ThisTree[T >: Untyped] <: Tree[T] }
class ValDef[-T >: Untyped] extends Tree[T] { type ThisTree[T >: Untyped] = ValDef[T] }

object P {
  def finalizeDef(md: Tree[Untyped], start: Int): md.ThisTree[Untyped] = md.asInstanceOf[md.ThisTree[Untyped]]
  def atSpan[T <: Tree[?]](span: Int)(t: T): T = t
  def f(start: Int): Tree[Untyped] = atSpan(start) {
    val vdef = new ValDef[Untyped]
    finalizeDef(vdef, start)
  }
}
