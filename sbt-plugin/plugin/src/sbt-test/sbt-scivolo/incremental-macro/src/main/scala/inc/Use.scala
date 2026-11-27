package inc

object Use:
  def main(args: Array[String]): Unit =
    java.nio.file.Files.writeString(java.nio.file.Paths.get("target/shout.txt"), Mac.shout("hi"))
