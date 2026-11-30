object Use:
  def a[T](g: G[T, ?]): Option[T] = g match
    case AsFile(file) => Some(file)
    case _            => None

class File
sealed trait G[+T, -R]
case class AsFile(output: File) extends G[File, Any]
