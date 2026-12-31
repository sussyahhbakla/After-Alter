#!/bin/sh
# Downloads the public projects, presets, plug-ins and documents used while developing into ./corpus (git-ignored).
# Nothing here is needed to build or run After Alter. Each repository has its own licence.
set -eu
cd "$(dirname "$0")/.."
mkdir -p corpus
cd corpus
export GIT_LFS_SKIP_SMUDGE=1
while read -r repo why; do
  [ -n "$repo" ] || continue
  dir=$(echo "$repo" | tr / _)
  [ -d "$dir" ] && continue
  echo "== $repo: $why"
  git clone --quiet --depth 1 "https://github.com/$repo" "$dir" || echo "   not available, skipped"
done <<'LIST'
forticheprod/py-aep project format description and an independent reader
LottieFiles/test-files small projects with frames rendered by After Effects
AsahiArt/aep-parser more sample projects
airbnb/lottie-web a player for After Effects animations
docsforadobe/after-effects-expression-reference expression language
docsforadobe/after-effects-scripting-guide object model and match names
docsforadobe/after-effects-plugin-guide plug-in API
potistudio/aexlo a plug-in host and the plug-in API layouts
bryful/F-s-PluginsProjects 152 real plug-ins with source
inlife/nexrender sample projects and presets
inlife/aftereffects-project-research sample .aepx projects
arpitkaran595/ae-text-presets-pack animation presets
LIST
echo "Done: $(find . -name '*.aep' -size +1k | wc -l) projects, $(find . -name '*.ffx' -size +1k | wc -l) presets"
