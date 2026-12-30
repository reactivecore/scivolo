// Arguments of aliases and match types that their results do not use may never reduce.

type Rec[X] = X match
  case Int => Rec[X]

type Constant[Unused] = Double

type Second[Unused, Y] = Y match
  case String => Double

def constant[X](d: Constant[Rec[X]]): Double = d
def second[X](d: Second[Rec[X], "hi"]): Double = d + 1

@main def unusedmatchtypes(): Unit =
  println(constant[Int](3d))
  println(second[Int](3d))
