package scivolo.zinc;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import xsbti.AnalysisCallback;
import xsbti.Logger;
import xsbti.Problem;
import xsbti.Reporter;
import xsbti.Severity;
import xsbti.VirtualFile;
import xsbti.compile.CompileProgress;
import xsbti.compile.CompilerInterface2;
import xsbti.compile.DependencyChanges;
import xsbti.compile.Output;

/**
 * Compiles the sources Zinc passes with Scivolo's scivolo-jvm, or scivolo-js for Scala.js, and
 * reports its classes, the API of those that are not local as far as test discovery reads it, its
 * main classes and problems to Zinc; without dependencies, the plugin makes Zinc recompile all
 * sources on any change.
 */
public final class CompilerBridge implements CompilerInterface2 {
  /** Creates the bridge; Zinc loads it as a service. */
  public CompilerBridge() {}

  @Override
  public void run(
      VirtualFile[] sources,
      DependencyChanges changes,
      String[] options,
      Output output,
      AnalysisCallback callback,
      Reporter reporter,
      CompileProgress progress,
      Logger log) {
    Path out =
        output
            .getSingleOutputAsPath()
            .orElseThrow(() -> new IllegalArgumentException("Scivolo writes to one output directory"));
    Path report = createReport();
    try {
      Invocation invocation;
      try {
        invocation = Invocation.of(options, sources, out, report);
      } catch (IllegalArgumentException e) {
        Problem refused = ScivoloProblem.unpositioned(e.getMessage());
        reporter.log(refused);
        throw new Failed(Arrays.asList(options), Collections.singletonList(refused));
      }
      if (invocation.semanticdbDropped) {
        log.warn(() -> "scivolo-js writes no SemanticDB files; the SemanticDB options are ignored");
      }
      for (VirtualFile source : sources) {
        callback.startSource(source);
      }
      log.debug(() -> "[scivolo] " + String.join(" ", invocation.command));
      Ran ran = run(invocation);
      log.debug(() -> ran.output);
      List<Problem> problems = new ArrayList<>();
      Report.read(report, invocation, out, callback, problems);
      boolean errors = problems.stream().anyMatch(p -> p.severity() == Severity.Error);
      if (ran.exit != 0 && !errors) {
        problems.add(ScivoloProblem.unpositioned(invocation.program + " failed: " + ran.output.trim()));
      }
      boolean failed = ran.exit != 0 || errors;
      for (Problem p : problems) {
        reporter.log(p);
        callback.problem(p.category(), p.position(), p.message(), p.severity(), true);
      }
      if (failed) {
        throw new Failed(invocation.command, problems);
      }
      callback.apiPhaseCompleted();
      callback.dependencyPhaseCompleted();
    } finally {
      try {
        Files.deleteIfExists(report);
      } catch (IOException e) {
        log.debug(() -> "[scivolo] deleting " + report + ": " + e);
      }
    }
  }

  private static Path createReport() {
    try {
      return Files.createTempFile("scivolo-report", ".tsv");
    } catch (IOException e) {
      throw new IllegalStateException("creating Scivolo's report file", e);
    }
  }

  /** The exit code and the merged stdout and stderr of a finished Scivolo run. */
  private static final class Ran {
    final int exit;
    final String output;

    Ran(int exit, String output) {
      this.exit = exit;
      this.output = output;
    }
  }

  private static Ran run(Invocation invocation) {
    ProcessBuilder builder = new ProcessBuilder(invocation.command).redirectErrorStream(true);
    builder.directory(invocation.workingDirectory.toFile());
    try {
      Process process = builder.start();
      String text = readAll(process.getInputStream());
      return new Ran(process.waitFor(), text);
    } catch (IOException e) {
      throw new IllegalStateException("running " + invocation.command.get(0), e);
    } catch (InterruptedException e) {
      Thread.currentThread().interrupt();
      throw new IllegalStateException("interrupted while running " + invocation.program, e);
    }
  }

  private static String readAll(InputStream in) throws IOException {
    ByteArrayOutputStream bytes = new ByteArrayOutputStream();
    byte[] buffer = new byte[8192];
    for (int n; (n = in.read(buffer)) != -1; ) {
      bytes.write(buffer, 0, n);
    }
    return new String(bytes.toByteArray(), StandardCharsets.UTF_8);
  }

  /** The failure Zinc expects from a compiler bridge, with the problems of the run. */
  private static final class Failed extends xsbti.CompileFailed {
    private final String[] arguments;
    private final Problem[] problems;

    Failed(List<String> arguments, List<Problem> problems) {
      this.arguments = arguments.toArray(new String[0]);
      this.problems = problems.toArray(new Problem[0]);
    }

    @Override
    public String[] arguments() {
      return arguments;
    }

    @Override
    public Problem[] problems() {
      return problems;
    }

    @Override
    public String getMessage() {
      return "Compilation failed";
    }
  }
}
