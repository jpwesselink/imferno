#!/usr/bin/env bash
# Publish one docs build to the gh-pages branch, or remove a PR preview.
#
# Every change (site files, versions.json, root redirect) goes into a single
# commit on top of the current gh-pages. If another run pushed first, the push
# is rejected; we then start again from the new gh-pages, so concurrent runs
# (main, a release and several PR previews) never lose each other's work.
#
# Environment:
#   SITE           repository name, used in the root redirect (e.g. imferno)
#   DEPLOY_SUBDIR  target directory on gh-pages (beta, v1.2.3, pr-12)
#   DEPLOY_TYPE    stable | beta | pr | remove
#   DEPLOY_LABEL   label shown in the version switcher (not used for remove)
#   BUILD_DIR      built site to publish (not used for remove)
set -euo pipefail

: "${SITE:?}" "${DEPLOY_SUBDIR:?}" "${DEPLOY_TYPE:?}"
case "$DEPLOY_SUBDIR" in
  */* | . | .. | "") echo "bad DEPLOY_SUBDIR: $DEPLOY_SUBDIR" >&2; exit 1 ;;
esac
if [ "$DEPLOY_TYPE" != remove ]; then
  : "${BUILD_DIR:?}" "${DEPLOY_LABEL:?}"
  BUILD_DIR=$(cd "$BUILD_DIR" && pwd)
fi

SCRIPTS=$(cd "$(dirname "$0")" && pwd)
WT=$(mktemp -d)/gh-pages
git config --global user.name "github-actions[bot]"
git config --global user.email "github-actions[bot]@users.noreply.github.com"

for attempt in 1 2 3 4 5 6; do
  git worktree remove --force "$WT" 2>/dev/null || rm -rf "$WT"
  git worktree prune
  git branch -D gh-pages-new >/dev/null 2>&1 || true
  if git fetch --quiet origin gh-pages 2>/dev/null; then
    git worktree add --quiet --detach "$WT" FETCH_HEAD
  else
    # First deploy: start an empty branch (portable to older git).
    git worktree add --quiet --detach "$WT" HEAD
    git -C "$WT" checkout --quiet --orphan gh-pages-new
    git -C "$WT" rm -rfq --ignore-unmatch .
  fi

  if [ "$DEPLOY_TYPE" = remove ]; then
    rm -rf "${WT:?}/$DEPLOY_SUBDIR"
  else
    mkdir -p "$WT/$DEPLOY_SUBDIR"
    rsync -a --delete "$BUILD_DIR/" "$WT/$DEPLOY_SUBDIR/"
  fi

  (cd "$WT" && node "$SCRIPTS/update-versions.mjs")

  # Stable always moves the root redirect; beta only creates it when missing.
  if [ "$DEPLOY_TYPE" = stable ] || { [ "$DEPLOY_TYPE" = beta ] && [ ! -f "$WT/index.html" ]; }; then
    cat > "$WT/index.html" <<REDIRECT
<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta http-equiv="refresh" content="0; url=/${SITE}/${DEPLOY_SUBDIR}/">
  <link rel="canonical" href="https://jpwesselink.github.io/${SITE}/${DEPLOY_SUBDIR}/">
  <title>Redirecting to ${SITE} docs</title>
</head>
<body>
  <p>Redirecting to <a href="/${SITE}/${DEPLOY_SUBDIR}/">${SITE} ${DEPLOY_SUBDIR}</a>...</p>
</body>
</html>
REDIRECT
  fi
  touch "$WT/.nojekyll"

  git -C "$WT" add -A
  if git -C "$WT" diff --cached --quiet; then
    echo "gh-pages already up to date"
    exit 0
  fi
  if [ "$DEPLOY_TYPE" = remove ]; then
    git -C "$WT" commit --quiet -m "docs: remove ${DEPLOY_SUBDIR}"
  else
    git -C "$WT" commit --quiet -m "docs: deploy ${DEPLOY_SUBDIR}"
  fi

  if git -C "$WT" push --quiet origin HEAD:refs/heads/gh-pages; then
    echo "gh-pages updated: ${DEPLOY_TYPE} ${DEPLOY_SUBDIR} (attempt ${attempt})"
    exit 0
  fi
  echo "gh-pages moved on; retrying (attempt ${attempt})" >&2
  sleep $((attempt * 5))
done

echo "could not push to gh-pages after ${attempt} attempts" >&2
exit 1
