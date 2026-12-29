// Type members, parents and values of classes defined after the code whose types read them.
object Uses {
  def over(n: Any) = "any"
  def over(n: TypeName) = "type name"
  def kinds(refs: List[TypeRef]) = refs.map(r => r.paramName).map(n => over(n))
  def kind(r: TypeRef) = over(r.paramName)
  def size(ref: Ref) = ref match {
    case r: TypeRef => r.paramName.size + 1
    case _ => 0
  }
}

object laterclassaliases {
  def main(args: Array[String]): Unit = {
    val r = new TypeRef(new TypeLambda)
    println(Uses.kinds(List(r)))
    println(Uses.kind(r))
    println(Uses.size(r))
  }
}

abstract class Name { def size: Any }
class TypeName extends Name { def size: Int = 1 }
abstract class Lambda { type ThisName <: Name; def name: ThisName }
class TypeLambda extends Lambda { type ThisName = TypeName; def name = new TypeName }
abstract class Ref { type L <: Lambda; val binder: L; def paramName: binder.ThisName = binder.name }
class TypeRef(val binder: TypeLambda) extends Ref { type L = TypeLambda }
