import java.io.BufferedReader;
import java.io.File;
import java.io.InputStreamReader;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.ArrayList;

/**
 * Links each class named on stdin (one binary name per line) from a `URLClassLoader` over the
 * class path argument, without initializing it, and prints `NAME<TAB>ERROR` for each that fails,
 * e.g. by a `VerifyError` under `-Xverify:all`, the error's details up to the frame on one line.
 */
public class VerifyClasses {
  public static void main(String[] args) throws Exception {
    ArrayList<URL> urls = new ArrayList<>();
    for (String path : args[0].split(File.pathSeparator)) urls.add(new File(path).toURI().toURL());
    ClassLoader loader = new URLClassLoader(urls.toArray(new URL[0]), null);
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
    for (String name; (name = in.readLine()) != null; ) {
      try {
        Class.forName(name, false, loader).getDeclaredMethods();
      } catch (Throwable e) {
        String message = String.valueOf(e.getMessage()).split("\n  Current Frame")[0];
        System.out.println(name + "\t" + e.getClass().getName() + ": " + message.replaceAll("\\s+", " "));
      }
    }
  }
}
