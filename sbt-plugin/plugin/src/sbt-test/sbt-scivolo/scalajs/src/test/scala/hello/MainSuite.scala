package hello

class MainSuite extends munit.FunSuite {
  // A given Location: scivolo-js does not run munit's Location macro from its Scala.js jar (#303).
  given munit.Location = munit.Location("MainSuite.scala", 5)

  test("greeting") {
    assertEquals(Main.greeting("x"), "Hello, x")
  }
}
