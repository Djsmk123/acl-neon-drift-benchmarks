#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
owner=$(gh api user --jq .login)
name=acl-neon-drift-benchmarks
target="$owner/$name"
if ! git remote get-url origin >/dev/null 2>&1; then
  gh repo create "$target" --public --source=. --remote=origin --description "Rust Agent Contract Language and reproducible Flutter release benchmarks"
fi
case "$(git remote get-url origin)" in
  "https://github.com/$target"|"https://github.com/$target.git"|"git@github.com:$target.git") ;;
  *) echo "Unexpected origin. Inspect git remote -v before publishing." >&2; exit 1 ;;
esac
git push -u origin main
if gh api "repos/$target/pages" >/dev/null 2>&1; then
  method=PUT
else
  method=POST
fi
gh api --method "$method" "repos/$target/pages" -f 'source[branch]=main' -f 'source[path]=/docs' >/dev/null
gh api "repos/$target/pages" --jq .html_url
