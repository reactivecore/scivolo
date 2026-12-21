package embedding {
  object Sign { val combined = 1 }
  object Text { def apply(s: String): String = "object " + s }
}
package embedding.token {
  class Sign(val ty: Int)
  class Text(val s: String)
}
package embedding.frontend {
  import embedding.{Sign, Text}
  import embedding.token.*

  object Named {
    def sign: Int = new Sign(Sign.combined).ty
    def text: String = Text("a")
  }
}
package embedding.reversed {
  import embedding.token.*
  import embedding.{Sign, Text}

  object Named {
    def sign: Int = new Sign(Sign.combined).ty
    def text: String = Text("b")
  }
}

object Namedimportproxies {
  def main(args: Array[String]): Unit = {
    println(embedding.frontend.Named.sign)
    println(embedding.frontend.Named.text)
    println(embedding.reversed.Named.sign)
    println(embedding.reversed.Named.text)
  }
}
