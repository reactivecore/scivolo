package varargssam;

public interface Joiner {
    String join(int n, String... parts);

    static String call(Joiner f) {
        return f.join(2, "p", "q");
    }
}
