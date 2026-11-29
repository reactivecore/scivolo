package hello

class MainSuite extends munit.FunSuite {
  test("greeting") {
    assertEquals(Main.greeting("x"), "Hello, x")
  }
}
