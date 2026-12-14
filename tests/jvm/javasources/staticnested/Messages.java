import java.util.List;

public interface Messages {
  public class Simple {
    private final String name;

    public Simple(String name) {
      this.name = name;
    }

    public String toString() {
      return "Simple(" + name + ")";
    }

    public static class Deep {
      public String toString() {
        return "Deep";
      }
    }
  }

  public class Many {
    private final List<Simple> all;

    public Many(List<Simple> all) {
      this.all = all;
    }

    public List<Simple> getAll() {
      return all;
    }

    public static int deep(List<Simple.Deep> all) {
      return all.size();
    }
  }
}
