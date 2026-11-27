type M[X] = X match
  case Int => String
  case _ => Int

def g[X](x: X): M[X] = x match
  case _ => 1

type N[X] = X match
  case String => Int
  case Int => String
  case _ => Boolean

def h[X](x: X): N[X] = 1

type L[X] = X match
  case Int => String

def k[X](x: X): L[X] = "a"
