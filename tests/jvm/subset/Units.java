package subset;

public class Units {
  public static final int SCALE = 100;

  public static int scaled(int x) {
    return x * SCALE;
  }

  public int offset() {
    return 7;
  }
}
