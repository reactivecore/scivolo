import java.util as ju

class Puts[K, V] {
  def putAll(m: ju.Map[? <: K, ? <: V]): Int = m match {
    case m: ju.HashMap[?, ?] => m.size()
    case _                   => 0
  }
}
