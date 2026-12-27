object M:
  opaque type O = Int
  def arr: Array[O] = Array(1, 2)
  inline def sum(xs: O*): Int = xs.sum
