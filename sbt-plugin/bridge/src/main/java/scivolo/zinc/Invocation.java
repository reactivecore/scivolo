package scivolo.zinc;

import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import xsbti.PathBasedFile;
import xsbti.VirtualFile;

/**
 * The scivolo-jvm command line of a Zinc compile: Zinc's options, of which the plugin's own name
 * the distribution and the class path and source root become arguments, the rest compiler
 * options; Java sources are parsed for their declarations and left to Zinc's javac.
 */
final class Invocation {
  /** The option naming the Scivolo distribution, set by the plugin. */
  static final String HOME = "--scivolo-home=";

  /** The option that changes with the sources, the class path or the distribution, set by the plugin. */
  static final String STAMP = "--scivolo-stamp=";

  /** The names of the encoding Scivolo reads sources in. */
  private static final List<String> UTF_8 = Arrays.asList("utf-8", "utf8");

  final List<String> command;
  final Path workingDirectory;
  /** The sources by their path as given to scivolo-jvm. */
  final Map<String, VirtualFile> sources;

  private Invocation(List<String> command, Path workingDirectory, Map<String, VirtualFile> sources) {
    this.command = command;
    this.workingDirectory = workingDirectory;
    this.sources = sources;
  }

  /** Builds the invocation compiling `sources` into `out` with Zinc's `options`. */
  static Invocation of(String[] options, VirtualFile[] sources, Path out, Path report) {
    Path home = null;
    Path sourceRoot = Paths.get("").toAbsolutePath();
    List<String> classpath = new ArrayList<>();
    List<String> compilerOptions = new ArrayList<>();
    for (int i = 0; i < options.length; i++) {
      String o = options[i];
      if (o.startsWith(HOME)) {
        home = Paths.get(o.substring(HOME.length()));
      } else if (o.startsWith(STAMP)) {
        continue;
      } else if ((o.equals("-classpath") || o.equals("-cp")) && i + 1 < options.length) {
        classpath.add(options[++i]);
      } else if (o.equals("-sourceroot") && i + 1 < options.length) {
        sourceRoot = Paths.get(options[++i]).toAbsolutePath();
      } else if (o.equals("-d") && i + 1 < options.length) {
        i++;
      } else if (o.equals("-encoding") && i + 1 < options.length) {
        String encoding = options[++i];
        if (!UTF_8.contains(encoding.toLowerCase(Locale.ROOT))) {
          throw new IllegalArgumentException("Scivolo reads sources as UTF-8, not " + encoding);
        }
      } else {
        compilerOptions.add(o);
      }
    }
    if (home == null) {
      throw new IllegalArgumentException("no Scivolo distribution given (" + HOME + ")");
    }

    List<String> command = new ArrayList<>();
    command.add(home.resolve("bin").resolve("scivolo-jvm").toString());
    command.add("--no-javac");
    command.add("--report");
    command.add(report.toString());
    command.add("-d");
    command.add(out.toString());
    for (String entries : classpath) {
      for (String entry : entries.split(File.pathSeparator)) {
        Path p = Paths.get(entry).toAbsolutePath();
        if (!entry.isEmpty() && Files.exists(p) && !p.equals(out.toAbsolutePath())) {
          command.add("--cp");
          command.add(p.toString());
        }
      }
    }
    for (String o : compilerOptions) {
      command.add("--scalac-option=" + o);
    }

    Map<String, VirtualFile> byPath = new HashMap<>();
    for (VirtualFile source : sources) {
      if (!(source instanceof PathBasedFile)) {
        throw new IllegalArgumentException("Scivolo compiles files only, not " + source.id());
      }
      String path = ((PathBasedFile) source).toPath().toAbsolutePath().toString();
      byPath.put(path, source);
      command.add(path);
    }
    return new Invocation(command, sourceRoot, byPath);
  }
}
