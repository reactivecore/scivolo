package core

object Greeting:
  def of(name: String, mark: Char = '!'): String = s"Hi, $name$mark"
