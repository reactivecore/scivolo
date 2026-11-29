object ExportRenamedType {
  object x {
    class Good[T]
    type Al = Int
  }
  export x.Good as Bad
  export x.Al as Al2
  val b: Bad[Int] = new x.Good[Int]
  val a: Al2 = 1
}
