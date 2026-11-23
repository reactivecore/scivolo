package inheritedfields

object Interrupted extends java.io.InterruptedIOException {
  def h = { bytesTransferred = 5; bytesTransferred }
}

object Main {
  def main(args: Array[String]): Unit = println(Interrupted.h)
}
