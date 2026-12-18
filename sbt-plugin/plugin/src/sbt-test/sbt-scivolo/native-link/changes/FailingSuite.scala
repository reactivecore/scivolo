package hello

class FailingSuite extends munit.FunSuite {
  test("says goodbye") {
    assertEquals(Greeting.text, "Goodbye")
  }
}
