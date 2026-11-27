type M[X] = X match
  case Int => String
  case _ => Int

def f[X](x: X): M[X] = x match
  case _: Int => "int"
  case _ => 1

type IsString[X] <: Boolean = X match
  case String => true
  case _ => false

def isString(x: Any): IsString[x.type] = x match
  case _: String => true
  case _ => false
