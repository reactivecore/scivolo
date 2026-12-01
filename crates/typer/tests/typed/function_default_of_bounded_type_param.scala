object FunctionDefaultBounded {
  final class St[O](val items: List[O]) {
    def debug[O2 >: O](formatter: O2 => String = (o2: O2) => o2.toString): List[String] =
      items.map(o => formatter(o))
    def sized[O2 >: O <: AnyVal](f: O2 => Int = (o2: O2) => o2.hashCode): Int = 0
  }
}
