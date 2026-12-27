#!/bin/sh
# Checks on Linux that the Rust code of the project is right for macOS: the types and the
# lints, for Apple processors and for Intel processors, with the tests.
#
#     ./check-macos.sh
#
# Nothing is linked and no C code is built, so the check needs no tools from Apple and makes
# no program. It needs the two Rust targets once:
#
#     rustup target add aarch64-apple-darwin x86_64-apple-darwin
set -e
cd "$(dirname "$0")"

tools=$(mktemp -d)
trap 'rm -rf "$tools"' EXIT

# A stand-in for the C compiler of macOS, which this machine does not have. It makes an
# empty file where the compiler is asked for one.
cat > "$tools/cc" <<'EOF'
#!/bin/sh
out=
while [ $# -gt 0 ]; do
    case "$1" in
        -o) out=$2; shift ;;
        -o*) out=${1#-o} ;;
        --version|-v|-dumpversion|-dumpmachine) echo "clang version 17.0.0"; exit 0 ;;
    esac
    shift
done
[ -n "$out" ] && : > "$out"
exit 0
EOF
# A stand-in for the archiver: it makes an empty archive.
cat > "$tools/ar" <<'EOF'
#!/bin/sh
for word in "$@"; do
    case "$word" in *.a) : > "$word" ;; esac
done
exit 0
EOF
chmod +x "$tools/cc" "$tools/ar"

for target in aarch64-apple-darwin x86_64-apple-darwin; do
    name=$(echo "$target" | tr - _)
    env "CC_$name=$tools/cc" "CXX_$name=$tools/cc" "AR_$name=$tools/ar" CRATE_CC_NO_DEFAULTS=1 \
        cargo clippy --target "$target" --workspace --all-targets -- -D warnings
done
