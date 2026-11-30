class File

sealed trait G[+T]
case class AsFile(output: File) extends G[File]

def a[T](g: G[T]): T = g match
  case AsFile(file) => file
  case _            => ???

def b[T](g: G[T]): T = g match
  case f: AsFile => f.output
  case _         => ???
