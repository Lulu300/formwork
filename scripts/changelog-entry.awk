# Prints the CHANGELOG.md entry of version `v`, without its heading and leading blank lines.
# Usage: awk -v v=<version> -f scripts/changelog-entry.awk CHANGELOG.md
$0 ~ "^## \\[" v "\\]" { on = 1; next }
on && /^## \[/ { exit }
on && (seen || NF) { seen = 1; print }
