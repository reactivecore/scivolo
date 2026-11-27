import caps.Check

case class Login(token: String)

class LoginCheck extends Check[Login] {
  override type Result = (String, Int)

  override def check(value: Login): (String, Int) = (value.token, value.token.length)
}
