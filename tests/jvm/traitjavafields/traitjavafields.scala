trait T extends java.io.InterruptedIOException {
  def f = { bytesTransferred = 6; bytesTransferred + 1 }
}

class C extends java.io.InterruptedIOException with T

object traitjavafields {
  def main(args: Array[String]): Unit = println((new C).f)
}
