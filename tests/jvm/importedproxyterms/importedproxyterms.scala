package importedproxyterms

enum MessageId { case UnnecessaryNN, Other }

import MessageId.*

abstract class Message(val id: MessageId) { override def toString = s"${getClass.getSimpleName}($id)" }

class UnnecessaryNN(reason: String) extends Message(UnnecessaryNN)

object Test {
  def main(args: Array[String]): Unit = {
    println(new UnnecessaryNN("x"))
    println(UnnecessaryNN.ordinal)
    println(UnnecessaryNN("y"))
  }
}
