package hello

import java.nio.file.{Files, Paths}

object Main:
  def greeting: String = if (Name.value.isEmpty) "" else Greeting.text(Name.value)

  def main(args: Array[String]): Unit =
    Files.writeString(Paths.get("target/greeting.txt"), greeting)
