package hello

class GreetingSuite extends munit.FunSuite {
  test("greets") {
    assertEquals(Greeting.text, "Hello, Scivolo!")
  }
}
