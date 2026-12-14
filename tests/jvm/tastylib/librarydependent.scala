package scala.probe

class Dependent(b: annotlib.Box[Int]) { def d = b.dependent(2) }
