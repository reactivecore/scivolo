import lib.ParamConcat

object ParamConcats {
  def main(args: Array[String]): Unit =
    println(summon[ParamConcat.Aux[Unit, Unit, Unit]].name)
}
