import scala.quoted.*

object Lib { inline def listOf[T](using Quotes): String = Type.show[List[T]] }
