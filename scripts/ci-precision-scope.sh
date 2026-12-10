#!/usr/bin/env bash
# Route only existing expensive experiments; normal regression jobs always run.
# Unknown changes, missing comparison data and explicit full runs stay full.
set -eu
mode="$1"
base="$2"
emit() {
  echo "Precision scope ($mode): $1 ($2)"
  printf 'full=%s\n' "$1" >> "$GITHUB_OUTPUT"
  exit 0
}
case "$mode" in recognition|workbook) ;; *) emit true unknown-mode ;; esac
case "${GITHUB_EVENT_NAME:-}" in push|pull_request) ;; *) emit true explicit-full ;; esac
[[ "$base" =~ ^[0-9a-fA-F]{40}$ && "$base" != 0000000000000000000000000000000000000000 ]] || emit true missing-base
if ! git cat-file -e "$base^{commit}" 2>/dev/null; then
  git fetch --no-tags --depth=1 origin "$base" || emit true unavailable-base
fi
if [[ "$GITHUB_EVENT_NAME" == pull_request ]]; then
  [[ "$(git rev-parse HEAD^1 2>/dev/null)" == "$base" ]] || emit true ambiguous-pr-base
fi
changed="$(mktemp)"
trap 'rm -f "$changed"' EXIT
git diff --name-only --no-renames -z "$base" HEAD > "$changed" || emit true diff-failed
[[ -s "$changed" ]] || emit true empty-diff
while IFS= read -r -d '' path; do
  case "$mode:$path" in
    # Standalone recognition crate imports the three shared files below,
    # its own engine/fixtures and seed; it does not link the app/data crate.
    recognition:src-tauri/src/business_core/rules/catalog_membership.rs) emit true recognition-dependency ;;
    recognition:egui-app/src/*|recognition:crates/bando-data-access/src/*|recognition:src-tauri/src/business_core/output/*|recognition:src-tauri/src/business_core/rules/*|recognition:docs/*) ;;
    # These UI-only workbook entry points are not used by the isolated
    # aggregate benchmarks. Shared DB, gateway and other changes stay full.
    workbook:egui-app/src/client_master.rs|workbook:egui-app/src/client_manager.rs|workbook:egui-app/src/product_excel_ui.rs|workbook:docs/*) ;;
    *) emit true related-or-unknown ;;
  esac
done < "$changed"
emit false only-known-unrelated-paths
