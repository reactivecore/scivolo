import lib.*

object nestedopaques:
  def main(args: Array[String]): Unit =
    println(Units.direct)
    println(Units.Meters.nested)
    println(codecName[Units.Meters])
    println(shape[Units.Meters])
    println(Units.Meters.Deep.both)
