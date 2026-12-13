#!/usr/bin/env bash
# Fetches FormPly3D-Core into third_party/core when it is missing: as a Git submodule, or (ZIP
# download from GitHub, without Git) as an archive of exactly the commit in third_party/core.commit.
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
