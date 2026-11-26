package inc

class C extends T

object Main:
  def main(args: Array[String]): Unit =
    java.nio.file.Files.writeString(java.nio.file.Paths.get("target/sum.txt"), new C().sum.toString)
