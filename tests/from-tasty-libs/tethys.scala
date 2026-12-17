import tethys.*
import tethys.jackson.*
import tethys.derivation.auto.*

case class Customer(name: String, year: Int, last: Option[Long])

object TethysMain:
  def main(args: Array[String]): Unit =
    println("""{"name":"a","year":1}""".jsonAs[Customer])
