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
 * The scivolo-jvm command line of a Zinc compile of the sources Zinc passes, the scivolo-js one
 * under dotty's `-scalajs`, or the scivolo-aot one, writing NIR and TASTy, under the plugin's
 * `--scivolo-native`, which drops the options of Scala Native's compiler plugin that change only
 * source positions and refuses its others: Zinc's options, of which the plugin's own name the
 * distribution, and the class path (with the output directory, whose classes the sources not
 * recompiled left; after the boot class path sbt before 1.10 passes the Scala library in, whose
 * entries of the JVM's own are dropped; without the entries the plugin names as the distribution's
 * own) and source root become arguments, the
 * SemanticDB ones are passed on with the source root, the rest compiler options; Java sources are
 * parsed for their declarations and left to Zinc's javac (the plugin refuses them in a Scala
 * Native project).
 */
final class Invocation {
  /** The option naming the Scivolo distribution, set by the plugin. */
  static final String HOME = "--scivolo-home=";

  /** The option asking for the API and dependencies of the classes, set by the plugin. */
  static final String API = "--scivolo-api";

  /** The option that changes with the distribution, set by the plugin. */
  static final String STAMP = "--scivolo-stamp=";

  /** The option giving the number of threads of a compile, set by the plugin. */
  static final String THREADS = "--scivolo-threads=";

  /** The option giving the number of processes of a compile, set by the plugin. */
  static final String PROCESSES = "--scivolo-processes=";

  /** The options switching a quirk on or off (ADR 0152), passed to the program as they are. */
  private static final List<String> QUIRKS = Arrays.asList("--quirk=", "--no-quirk=");

  /** dotty's option compiling for Scala.js, set by sbt-scalajs. */
  static final String SCALA_JS = "-scalajs";

  /** The option compiling a Scala Native project, set by the plugin. */
  static final String NATIVE = "--scivolo-native";

  /** The prefix of the options of Scala Native's compiler plugin, refused under `NATIVE`. */
  private static final String SCALA_NATIVE_PLUGIN = "-P:scalanative:";

  /** The options of Scala Native's compiler plugin that change only positions, dropped under `NATIVE`. */
  private static final List<String> SCALA_NATIVE_POSITIONS =
      Arrays.asList(SCALA_NATIVE_PLUGIN + "positionRelativizationPaths:", SCALA_NATIVE_PLUGIN + "mapSourceURI:");

  /** The option naming a class path entry the distribution brings itself, set by the plugin. */
  static final String PROVIDED = "--scivolo-provided=";

  /** dotty's names of the option giving the class path searched first. */
  private static final List<String> BOOT_CLASSPATH = Arrays.asList("-bootclasspath", "--boot-class-path");

  /** The names of the encoding Scivolo reads sources in. */
  private static final List<String> UTF_8 = Arrays.asList("utf-8", "utf8");

  /** The name of the Scivolo program run, `scivolo-jvm` or `scivolo-js`. */
  final String program;
  final List<String> command;
  final Path workingDirectory;
  /** The sources Zinc passed by their path as given to scivolo-jvm; the other listed ones lack. */
  final Map<String, VirtualFile> sources;

  private Invocation(List<String> command, Path workingDirectory, Map<String, VirtualFile> sources) {
    this.program = Paths.get(command.get(0)).getFileName().toString();
    this.command = command;
    this.workingDirectory = workingDirectory;
    this.sources = sources;
  }

  /**
   * Builds the invocation compiling `sources` into `out` with Zinc's `options`.
   */
  static Invocation of(String[] options, VirtualFile[] sources, Path out, Path report) {
    Path home = null;
    boolean semanticdb = false;
    boolean api = false;
    boolean scalaJs = false;
    boolean nativ = false;
    List<Path> provided = new ArrayList<>();
    String threads = null;
    String processes = null;
    Path sourceRoot = Paths.get("").toAbsolutePath();
    List<String> bootClasspath = new ArrayList<>();
    List<String> classpath = new ArrayList<>();
    List<String> compilerOptions = new ArrayList<>();
    List<String> quirks = new ArrayList<>();
    List<String> semanticdbOptions = new ArrayList<>();
    for (int i = 0; i < options.length; i++) {
      String o = options[i];
      if (QUIRKS.stream().anyMatch(o::startsWith)) {
        quirks.add(o);
      } else if (o.startsWith(HOME)) {
        home = Paths.get(o.substring(HOME.length()));
      } else if (o.startsWith(STAMP)) {
        continue;
      } else if (o.startsWith(THREADS)) {
        threads = o.substring(THREADS.length());
      } else if (o.startsWith(PROCESSES)) {
        processes = o.substring(PROCESSES.length());
      } else if (o.equals(API)) {
        api = true;
      } else if (o.equals(SCALA_JS)) {
        scalaJs = true;
      } else if (o.equals(NATIVE)) {
        nativ = true;
      } else if (o.startsWith(PROVIDED)) {
        provided.add(absolute(o.substring(PROVIDED.length())));
      } else if ((o.equals("-classpath") || o.equals("-cp")) && i + 1 < options.length) {
        classpath.add(options[++i]);
      } else if (BOOT_CLASSPATH.contains(o) && i + 1 < options.length) {
        bootClasspath.add(options[++i]);
      } else if (o.equals("-sourceroot") && i + 1 < options.length) {
        sourceRoot = Paths.get(options[++i]).toAbsolutePath();
      } else if (o.equals("-d") && i + 1 < options.length) {
        i++;
      } else if (o.equals("-Xsemanticdb") || o.equals("-Ysemanticdb") || o.equals("-semanticdb-text")) {
        semanticdb |= !o.equals("-semanticdb-text");
        semanticdbOptions.add(o);
      } else if (o.startsWith("-semanticdb-target:")) {
        semanticdbOptions.add(o.substring(0, o.indexOf(':') + 1) + absolute(o.substring(o.indexOf(':') + 1)));
      } else if (o.equals("-semanticdb-target") && i + 1 < options.length) {
        semanticdbOptions.add(o + ":" + absolute(options[++i]));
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
    if (nativ) {
      compilerOptions.removeIf(o -> SCALA_NATIVE_POSITIONS.stream().anyMatch(o::startsWith));
      for (String o : compilerOptions) {
        if (o.startsWith(SCALA_NATIVE_PLUGIN)) {
          throw new IllegalArgumentException(
              "Scivolo does not support the option " + o + " of Scala Native's compiler plugin; "
                  + "remove it or use disablePlugins(ScivoloPlugin)");
        }
      }
    }

    List<String> command = new ArrayList<>();
    String program = scalaJs ? "scivolo-js" : nativ ? "scivolo-aot" : "scivolo-jvm";
    command.add(home.resolve("bin").resolve(program).toString());
    if (scalaJs) {
      command.add("--dependency-classpath");
    } else if (!nativ) {
      command.add("--no-javac");
    }
    if (api) {
      command.add("--zinc-api");
    }
    if (threads != null) {
      command.add("--threads");
      command.add(threads);
    }
    if (processes != null && !nativ) {
      command.add("--processes");
      command.add(processes);
    }
    command.addAll(quirks);
    command.add("--report");
    command.add(report.toString());
    command.add("-d");
    command.add(out.toString());
    List<Path> ofTheJvm = entries(System.getProperty("sun.boot.class.path", ""));
    for (String path : bootClasspath) {
      List<Path> boot = entries(path);
      boot.removeAll(ofTheJvm);
      addClasspath(command, boot, provided);
    }
    for (String path : classpath) {
      addClasspath(command, entries(path), provided);
    }
    if (semanticdb) {
      compilerOptions.addAll(semanticdbOptions);
      compilerOptions.add("-sourceroot:" + sourceRoot);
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

  /** Adds the `entries` that exist and are not `provided` to the class path of `command`. */
  private static void addClasspath(List<String> command, List<Path> entries, List<Path> provided) {
    for (Path p : entries) {
      if (Files.exists(p) && !provided.contains(p)) {
        command.add("--cp");
        command.add(p.toString());
      }
    }
  }

  /** The entries of class path `path`. */
  private static List<Path> entries(String path) {
    List<Path> entries = new ArrayList<>();
    for (String entry : path.split(File.pathSeparator)) {
      if (!entry.isEmpty()) {
        entries.add(absolute(entry));
      }
    }
    return entries;
  }

  /** The normalized absolute path of `path`, relative to sbt's working directory. */
  private static Path absolute(String path) {
    return Paths.get(path).toAbsolutePath().normalize();
  }
}
