package accessororder

class Box[T](private val x: T):
  private var y: T = x
  inline def copyFrom[U](c: Box[U]): U = { c.y = c.x; c.y }
