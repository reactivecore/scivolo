trait Glob
case object Star extends Glob { def width = 1 }
case object Mark extends Glob
case object Solo
