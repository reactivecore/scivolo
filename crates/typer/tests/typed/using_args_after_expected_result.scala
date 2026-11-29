trait Ctx
trait Mon:
  type Context <: Ctx
class Body extends Ctx
trait Inst extends Mon:
  type Context = Body
class Arg[C <: Ctx](using val am: Mon { type Context = C })

given inst: Inst = ???

def failing(using Mon): Arg[Body] = new Arg()
