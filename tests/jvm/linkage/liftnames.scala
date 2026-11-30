package liftnames

class LogVisitor(val name: String, val log: String => Unit = s => println(s"log: " + s))
