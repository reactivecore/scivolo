package pa {
  package object po {
    var counter: Int = 0
    val arr = Array(1, 2)
    object in { var z = 1 }
  }
}

/** Assignments with an operator to variables of a package object. */
@main def packageobjectvars(): Unit = {
  pa.po.counter += 1
  pa.po.in.z += 1
  pa.po.arr(0) += 4
  println(pa.po.counter)
  println(pa.po.in.z)
  println(pa.po.arr(0))
}
