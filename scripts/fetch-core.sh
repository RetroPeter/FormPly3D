#!/usr/bin/env bash
# Holt FormPly3D-Core nach third_party/core, wenn es fehlt: per Git-Submodul, oder (ZIP-Download
# von GitHub, ohne Git) als Archiv genau des Stands aus third_party/core.commit.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -f third_party/core/Cargo.toml ] && exit 0
if git rev-parse --git-dir >/dev/null 2>&1; then
    git submodule update --init --recursive
    exit 0
fi
commit="$(tr -d '[:space:]' < third_party/core.commit)"
echo "FormPly3D-Core fehlt: lade Stand $commit …"
rm -rf third_party/core && mkdir -p third_party/core
curl -fsSL "https://github.com/RetroPeter/FormPly3D-Core/archive/$commit.tar.gz" | tar -xz --strip-components=1 -C third_party/core
