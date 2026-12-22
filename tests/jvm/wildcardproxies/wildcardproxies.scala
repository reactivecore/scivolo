package embedding {
  trait Text
}
package embedding.token {
  class Text(val s: String) { override def toString = "class " + s }
}
package embedding.frontend {
  import embedding.Text
  import embedding.token.*
  object Named {
    def text: Any = Text("a")
  }
}

object O {
  class Foo(val x: Int) { override def toString = "Foo " + x }
  object I { trait Foo; val f: Any = Foo(1) }
}

object Test {
  def main(args: Array[String]): Unit = {
    println(embedding.frontend.Named.text)
    println(O.I.f)
  }
}
