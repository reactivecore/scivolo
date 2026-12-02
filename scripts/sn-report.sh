#!/usr/bin/env bash
# Runs the JUnit tests built by `scripts/sn-tests.sh all` in groups and prints a Markdown table
# of passed, failed and skipped tests per group, also to report.md in SCIVOLO_REPORT (default
# tmp/sn-report), where the per-group output lands too. SCIVOLO_TIMEOUT (default 60 s) bounds
# each group. Exits 1 if a group other than a known failure did not complete or passed no test and,
# unless SCIVOLO_REPORT is set, if scripts/sn_gate.py finds a difference from tests/sn.
set -uo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
out=${SCIVOLO_REPORT:-$root/tmp/sn-report}
mkdir -p "$out"
groups=(
  "language:scala.:-org.scalanative:-scala.scalanative"
  "scala.scalanative:scala.scalanative."
  "java.lang:testsuite.javalib.lang."
  "java.io:testsuite.javalib.io."
  "java.net:testsuite.javalib.net."
  "java.math:testsuite.javalib.math."
  "java.nio:testsuite.javalib.nio."
  "java.util:testsuite.javalib.util.:-concurrent"
  "java.util.concurrent:testsuite.javalib.util.concurrent."
  "niobuffer:testsuite.niobuffer."
  "posixlib:testsuite.posixlib."
  "runtime:testsuite.runtime."
  "java.lang.invoke:testsuite.javalib.invoke."
)
# The test classes no group above selects.
other=other
for g in "${groups[@]}"; do
  IFS=: read -ra parts <<<"${g#*:}"
  for p in "${parts[@]}"; do [[ $p == -* ]] || other+=":-$p"; done
done
groups+=("$other")
# Known failures that end the VM: test class and issue. Each runs alone, in its own row, and
# does not fail the report.
known=()
excludes=()
for k in ${known[@]+"${known[@]}"}; do excludes+=("-${k%%:*}"); done
report() {
  local incomplete=0 total_p=0 total_f=0 total_s=0
  echo "| Group | Passed | Failed | Skipped | Completed |"
  echo "|---|---:|---:|---:|---|"
  for g in "${groups[@]}" ${known[@]+"${known[@]}"}; do
    IFS=: read -r name filters <<<"$g"
    file=$name
    if [[ $filters == \#* ]]; then
      args=("$name"); file=${name##*.}; name="known failure $file ($filters)"
    else
      IFS=: read -ra args <<<"$filters"; args+=(${excludes[@]+"${excludes[@]}"})
    fi
    SCIVOLO_TIMEOUT=${SCIVOLO_TIMEOUT:-60} "$root/scripts/sn-run.sh" "${args[@]}" >"$out/$file.txt" 2>&1
    p=$(grep -c '^PASS' "$out/$file.txt"); f=$(grep -c '^FAIL' "$out/$file.txt"); s=$(grep -c '^SKIP' "$out/$file.txt")
    done=$(grep -q '^passed ' "$out/$file.txt" && echo yes || tail -1 "$out/$file.txt" | cut -c1-60)
    if [[ $file == "$name" ]]; then [ "$done" = yes ] && [ "$p" -gt 0 ] || incomplete=1; fi
    total_p=$((total_p + p)); total_f=$((total_f + f)); total_s=$((total_s + s))
    echo "| $name | $p | $f | $s | $done |"
  done
  echo "| **total** | **$total_p** | **$total_f** | **$total_s** | |"
  return $incomplete
}
rm -f "$out"/*.txt
report | tee "$out/report.md"
status=$?
if [ -z "${SCIVOLO_REPORT:-}" ]; then python3 "$root/scripts/sn_gate.py" "$out" || status=1; fi
exit $status
