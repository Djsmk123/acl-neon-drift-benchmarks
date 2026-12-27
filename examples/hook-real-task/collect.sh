#!/bin/sh
# Trusted collector, run by `acl hook stop` in the project root. Prints the contract's outputs.
build_ok=false; help_ok=false; passed=0; failed=0
if cargo build --locked -q >/dev/null 2>&1; then
  build_ok=true
  results=$(cargo test --locked 2>&1 | grep '^test result:')
  passed=$(printf '%s\n' "$results" | sed -n 's/.* \([0-9][0-9]*\) passed.*/\1/p' | awk '{s+=$1} END {print s+0}')
  failed=$(printf '%s\n' "$results" | sed -n 's/.* \([0-9][0-9]*\) failed.*/\1/p' | awk '{s+=$1} END {print s+0}')
  [ -z "$results" ] && failed=1
  help=$(./target/debug/acl --help 2>/dev/null); code=$?
  ./target/debug/acl >/dev/null 2>&1; bare=$?
  help_ok=true
  [ "$code" -eq 0 ] && [ "$bare" -eq 2 ] || help_ok=false
  for word in check build run verify replay init update validate-update gate hook; do
    printf '%s' "$help" | grep -qw -- "$word" || help_ok=false
  done
fi
printf '{"build_ok":%s,"help_ok":%s,"tests_failed":%s,"tests_passed":%s}\n' "$build_ok" "$help_ok" "$failed" "$passed"
