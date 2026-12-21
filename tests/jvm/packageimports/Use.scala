package zz

private[zz] transparent trait Version { def hello: String = "hello" }

@main def Test(): Unit = println(zz.Tag.hello)
