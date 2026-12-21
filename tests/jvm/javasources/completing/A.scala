package completing

class Base { class In { override def toString = "Base.In" } }
trait Root { class Deep { override def toString = "Root.Deep" } }
trait Late extends Root
trait Tr[T]

class ByMember extends Base with Tr[J1.N] { def again = new J1().in() }
class BySelf extends Tr[J2] with Late { def again = new J2().deep() }

class Arg(s: String) { class In { override def toString = "Arg.In" } }
class ByArgument extends Arg(Made.text) { def again = new J3().in() }
object Made { def text = new Text().of(null) }
