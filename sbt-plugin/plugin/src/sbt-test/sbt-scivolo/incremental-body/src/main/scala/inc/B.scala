package inc

object B:
  def twice: Int = A.value * 2

  def main(args: Array[String]): Unit =
    java.nio.file.Files.writeString(java.nio.file.Paths.get("target/twice.txt"), twice.toString)
