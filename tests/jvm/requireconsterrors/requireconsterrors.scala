import scala.compiletime.testing.{typeCheckErrors, typeChecks}

inline def tr(inline key: String): String = {
  scala.compiletime.requireConst(key)
  key
}

object requireconsterrors {
  def main(args: Array[String]): Unit = {
    println(typeChecks("""val k = "x"; tr(k)"""))
    println(typeCheckErrors("""val k = "x"; tr(k)""").map(_.message))
    println(typeCheckErrors("""val k = "x"; tr(k)""").map(e => (e.lineContent, e.column)))
    println(typeCheckErrors("""val k = "x"; tr(k + "y")""").map(_.message))
    println(typeCheckErrors("""val k = "x"; scala.compiletime.requireConst(k)""").map(e => (e.message, e.column)))
    println(typeChecks("""tr("lit")"""))
    println(tr("lit"))
  }
}
