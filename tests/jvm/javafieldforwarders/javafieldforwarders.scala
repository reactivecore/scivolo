object Interrupted extends java.io.InterruptedIOException:
  def h = { bytesTransferred = 5; bytesTransferred }

object Javafieldforwarders:
  def main(args: Array[String]): Unit =
    println(Interrupted.h)
    val statics = Class.forName("Interrupted").getDeclaredMethods.filter(m => java.lang.reflect.Modifier.isStatic(m.getModifiers))
    println(statics.map(_.getName).filter(n => n == "h" || n == "bytesTransferred").mkString(", "))
