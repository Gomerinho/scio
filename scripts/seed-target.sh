#!/usr/bin/env bash
# Amorce target/ d'un nouveau worktree par copie reflink (btrfs, xfs) du checkout compilé le plus récemment.
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
cd "$(git rev-parse --show-toplevel)"

if [ -e target ]; then
  echo "target/ existe déjà : rien à amorcer"
  exit 0
fi

mapfile -t SOURCES < <(git worktree list --porcelain | sed -n 's/^worktree //p' | while IFS= read -r dir; do
  debug="$dir/target/debug"
  if [ -f "$debug/.cargo-build-lock" ] && [ -d "$debug/build" ]; then
    printf '%s\t%s\n' "$(stat -c %Y "$debug/build")" "$debug"
  fi
done | sort -rn | cut -f 2-)

SEED="target.seed.$$"
trap 'rm -rf "$SEED"' EXIT

for src in "${SOURCES[@]}"; do
  # Cargo garde ce verrou en exclusif pendant qu'il compile : on passe au checkout suivant.
  exec 9<"$src/.cargo-build-lock"
  flock -s -n 9 || continue
  mkdir -p "$SEED/debug"
  if ! cp -a --reflink=always "$src/build" "$SEED/debug/" 2>/dev/null; then
    echo "copie reflink impossible : compilation à froid"
    exit 0
  fi
  exec 9<&-
  # Cargo compare des dates : du code de scio compilé sur une autre branche pourrait passer pour à jour.
  CARGO_TARGET_DIR="$SEED" cargo clean -q --offline -p scio -p scio-core
  mv "$SEED" target
  echo "target/ amorcé depuis $src"
  exit 0
done

echo "aucun checkout compilé disponible : compilation à froid"
