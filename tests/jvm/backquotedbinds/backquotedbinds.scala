sealed trait Tpe
case class Obj(props: Map[String, Ann]) extends Tpe
case object Str extends Tpe
case class Ann(`type`: Tpe, doc: Option[String])

object backquotedbinds:
  def names(name: String, o: Obj): List[String] =
    name :: o.props.toList.collect {
      case (k, Ann(`type`: Obj, _)) => names(s"$name.$k", `type`)
    }.flatten

  def described(x: Any): String = x match
    case `val`: Int if `val` > 0 => s"positive ${`val`}"
    case Text: String => s"text $Text"
    case _ => "other"

  def main(args: Array[String]): Unit =
    println(names("a", Obj(Map("b" -> Ann(Obj(Map.empty), None), "c" -> Ann(Str, None)))))
    println(List(1, -1, "s").map(described))
