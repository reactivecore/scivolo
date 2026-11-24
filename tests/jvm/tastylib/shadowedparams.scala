abstract class Lock(c: String) {
  final def channel(): String = c
  def size(n: Int): Int = n
}

final class LockImpl(channel: String, size: Int) extends Lock(channel) {
  def open: Boolean = channel.isEmpty
  def total: Int = size + 1
}
