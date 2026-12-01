object OverloadRefinedMemberLater {
  def f(k: Key { type P = Int }): String = "refined"
  def f(k: Any): String = "any"
  val r = f(new IntKey)
}
abstract class Key { type P }
class IntKey extends Key { type P = Int }
