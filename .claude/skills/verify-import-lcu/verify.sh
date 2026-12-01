#!/usr/bin/env bash
set -euo pipefail

SKILL="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(git -C "$SKILL" rev-parse --show-toplevel)"
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="$ROOT/target/verify-import-lcu"
HARNESS_REL=".claude/skills/verify-import-lcu/harness"
BASELINE="$SKILL/known-findings.json"
COVERED=(
  crates/scio-core/src/lcu/mod.rs
  crates/scio-core/src/lcu/item_sets.rs
  crates/scio-core/src/lcu/types.rs
  crates/scio-core/src/connector.rs
  crates/scio-core/src/http.rs
  src-tauri/src/lib.rs
  src-tauri/src/connectors.rs
)

drift() {
  local skill_md="$SKILL/SKILL.md" sha stat
  if [[ ! -f "$skill_md" ]]; then
    echo "Dérive : SKILL.md introuvable à côté de verify.sh, impossible de lire le commit de synchronisation." >&2
    return 2
  fi
  sha="$(sed -n 's/.*Commit de synchronisation : `\([0-9a-f]\{7,40\}\)`.*/\1/p' "$skill_md" | head -n 1)"
  if [[ -z "$sha" ]]; then
    echo "Dérive : ligne « Commit de synchronisation : \`<sha>\` » absente de SKILL.md." >&2
    return 2
  fi
  if ! git -C "$ROOT" cat-file -e "$sha^{commit}" 2>/dev/null; then
    echo "Dérive : le commit $sha de SKILL.md est introuvable dans ce dépôt." >&2
    return 2
  fi
  stat="$(git -C "$ROOT" diff --stat "$sha" -- "${COVERED[@]}")"
  if [[ -z "$stat" ]]; then
    echo "Dérive : à jour (fichiers couverts identiques au commit $sha)."
    return 0
  fi
  echo "Dérive : les fichiers couverts ont changé depuis $sha :"
  echo "$stat"
  return 1
}

build_harness() {
  local log
  log="$(mktemp)"
  cp "$ROOT/Cargo.lock" "$1/$HARNESS_REL/Cargo.lock"
  if cargo build --release -q --manifest-path "$1/$HARNESS_REL/Cargo.toml" 2>"$log"; then
    rm -f "$log"
    return 0
  fi
  cat "$log" >&2
  rm -f "$log"
  return 1
}

check() {
  drift >&2 || true
  if ! build_harness "$ROOT"; then
    echo "Échec de compilation du harnais." >&2
    exit 2
  fi
  local code=0
  "$CARGO_TARGET_DIR/release/verify-import-lcu" --baseline "$BASELINE" "$@" || code=$?
  exit "$code"
}

prepare_copy() {
  local dest="$1"
  rm -rf "$dest"
  mkdir -p "$dest/src-tauri" "$dest/$(dirname "$HARNESS_REL")"
  cp "$ROOT/Cargo.toml" "$ROOT/Cargo.lock" "$dest/"
  cp -r "$ROOT/crates" "$dest/crates"
  cp -r "$ROOT/rules" "$dest/rules"
  cp "$ROOT/src-tauri/Cargo.toml" "$dest/src-tauri/"
  cp -r "$ROOT/src-tauri/src" "$dest/src-tauri/src"
  [[ -f "$ROOT/src-tauri/build.rs" ]] && cp "$ROOT/src-tauri/build.rs" "$dest/src-tauri/"
  cp -r "$SKILL/harness" "$dest/$HARNESS_REL"
  rm -rf "$dest/$HARNESS_REL/target"
}

field() {
  awk -F'\t' -v key="$1" '$1 == key' "$2"
}

judge_mutant() {
  local code="$1" out="$2" rule="$3" fresh=0
  field NOUVELLE "$out" | awk -F'\t' -v r="$rule" 'index($2, r " ") == 1 { found = 1 } END { exit !found }' && fresh=1
  if [[ "$code" -eq 1 && "$fresh" -eq 1 ]]; then
    echo "TUÉ"
  else
    echo "SURVIT (exit $code)"
  fi
}

judge_fix() {
  local code="$1" out="$2" ids="$3" id problems="" fresh
  [[ "$code" -eq 1 ]] || problems+="exit $code ; "
  for id in ${ids//+/ }; do
    field CONSTAT "$out" | awk -F'\t' -v id="$id" '$2 == id && $3 == "absent" { ok = 1 } END { exit !ok }' || problems+="$id toujours présent ; "
  done
  fresh="$(field NOUVELLE "$out" | wc -l)"
  if [[ -n "$problems" ]]; then echo "ÉCHEC (${problems% ; })"; elif [[ "$fresh" -eq 0 ]]; then echo "OK"; else echo "OK ($fresh signatures nouvelles démasquées ou renommées, à relire)"; fi
}

mutants() {
  local base="$ROOT/target/verify-import-lcu-mutants" failed=0 patch kind name dest out code verdict key
  mkdir -p "$base"
  local rows=()
  for patch in "$SKILL"/mutants/*.patch "$SKILL"/fixes/*.patch; do
    [[ -f "$patch" ]] || continue
    kind="$(basename "$(dirname "$patch")")"
    name="$(basename "$patch" .patch)"
    dest="$base/$kind-$name"
    prepare_copy "$dest"
    if ! (cd "$dest" && patch -p1 -s < "$patch"); then
      echo "Le patch $kind/$name ne s'applique pas." >&2
      exit 2
    fi
    if ! build_harness "$dest"; then
      echo "Échec de compilation avec le patch $kind/$name." >&2
      exit 2
    fi
    out="$dest/sortie.txt"
    code=0
    "$CARGO_TARGET_DIR/release/verify-import-lcu" --baseline "$BASELINE" >"$out" 2>"$dest/erreur.txt" || code=$?
    if [[ "$kind" == "mutants" ]]; then
      verdict="$(judge_mutant "$code" "$out" "${name%%-*}")"
      key="mutant"
    else
      verdict="$(judge_fix "$code" "$out" "${name%%-*}")"
      key="correctif"
    fi
    rows+=("$key|$name|$verdict")
    [[ "$verdict" == TUÉ* || "$verdict" == OK* ]] || failed=1
  done
  printf '\n%-10s %-34s %s\n' "TYPE" "NOM" "VERDICT"
  local row
  for row in "${rows[@]}"; do
    IFS='|' read -r key name verdict <<<"$row"
    printf '%-10s %-34s %s\n' "$key" "$name" "$verdict"
  done
  exit "$failed"
}

cmd="${1:-check}"
[[ $# -gt 0 ]] && shift
case "$cmd" in
  check) check "$@" ;;
  drift) drift || exit $? ;;
  mutants) mutants ;;
  *) echo "usage : verify.sh [check [--all] [--dump-baseline] | drift | mutants]" >&2; exit 2 ;;
esac
