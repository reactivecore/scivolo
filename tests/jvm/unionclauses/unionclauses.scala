class Tree[+T](val kind: String)
class ValDef[+T] extends Tree[T]("val")
class TypeDef[+T] extends Tree[T]("type")

type Untyped = String | Null
type ParamClause = List[ValDef[Untyped]] | List[TypeDef[Untyped]]

def defDef(paramss: List[ParamClause]): String =
  paramss.map(ps => ps.map(_.kind).mkString("(", ", ", ")")).mkString

def mkVal(s: String): ValDef[String] = ValDef()
def mkType(s: String): TypeDef[String] = TypeDef()

def build(paramss: List[List[String]]): String =
  defDef(paramss.map {
    case ps @ ("T" :: _) => ps.map(p => mkType(p))
    case ps => ps.map(p => mkVal(p))
  })

@main def unionclauses = println(build(List(List("T", "U"), List("x"))))
