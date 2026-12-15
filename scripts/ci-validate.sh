#!/usr/bin/env bash
# Lightweight repository checks. Run inside a current Arch Linux container.
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

failures=0
check() {
    local label="$1"; shift
    printf '\n[check] %s\n' "$label"
    if "$@"; then
        echo "[ok] $label"
    else
        echo "::error::$label failed"
        failures=$((failures + 1))
    fi
}

echo "[tackintosh] Static validation"

if ! id builder >/dev/null 2>&1; then
    useradd -m builder
fi

check "Bash syntax" bash -c '
    set -e
    while IFS= read -r -d "" file; do
        bash -n "$file"
    done < <(find . -path ./.git -prune -o -type f \( -name "*.sh" -o -name PKGBUILD \) -print0)
'

check "PKGBUILD metadata parsing" bash -c '
    set -e
    found=0
    while IFS= read -r -d "" file; do
        found=1
        (cd "$(dirname "$file")" && runuser -u builder -- makepkg --printsrcinfo >/dev/null)
    done < <(find packages desktop-package -type f -name PKGBUILD -print0 2>/dev/null)
    [ "$found" -eq 1 ]
'

check "Package dependency resolution" python scripts/check-package-deps.py

if command -v namcap >/dev/null 2>&1; then
    echo
    echo "[check] namcap package review (findings are advisory)"
    while IFS= read -r -d "" file; do
        echo "--- $file"
        namcap "$file" || echo "::warning::namcap reported findings for $file"
    done < <(find packages desktop-package -type f -name PKGBUILD -print0 2>/dev/null)
else
    echo "::warning::namcap is unavailable; PKGBUILD parser validation still ran"
fi

if command -v shellcheck >/dev/null 2>&1; then
    check "ShellCheck errors" bash -c '
        set -e
        mapfile -d "" files < <(find scripts -type f -name "*.sh" -print0)
        (("${#files[@]}" == 0)) || shellcheck --severity=error "${files[@]}"
    '
else
    echo "::warning::ShellCheck is unavailable; Bash syntax validation still ran"
fi

check "GitHub Actions YAML syntax" ruby -e '
    require "yaml"
    Dir.glob(".github/workflows/*.{yml,yaml}").each do |file|
      YAML.parse_file(file)
      puts "  parsed #{file}"
    end
'

check "Local Markdown links" python scripts/check-doc-links.py

if [ "$failures" -ne 0 ]; then
    echo "::error::$failures validation check(s) failed"
    exit 1
fi

echo
echo "[tackintosh] All blocking validation checks passed."
