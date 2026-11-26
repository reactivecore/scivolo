package hello

import java.nio.file.{Files, Paths}
import org.scalatest.flatspec.AnyFlatSpec
import org.scalatest.matchers.should.Matchers

class MainSpec extends AnyFlatSpec with Matchers:
  "Main" should "greet" in {
    Main.greeting shouldBe "Hello, Scivolo"
    assert(Main.greeting.startsWith("Hello"))
    Files.writeString(Paths.get("target/scalatest.txt"), Main.greeting)
  }
