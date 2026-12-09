#!/usr/bin/env bash
set -euo pipefail

git_ref=""
remote=""
print_version=0

while [ $# -gt 0 ]; do
    case "$1" in
        --ref)
            git_ref="$2"
            shift 2
            ;;
        --remote)
            remote="$2"
            shift 2
            ;;
        --print-version)
            print_version=1
            shift
            ;;
        *)
            echo "error: unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

if [ -n "$git_ref" ]; then
    cargo_toml="$(git show "${git_ref}:Cargo.toml")"
else
    cargo_toml="$(cat Cargo.toml)"
fi

version="$(
    awk '
        /^\[package\]/ { in_pkg = 1; next }
        /^\[/ { in_pkg = 0 }
        in_pkg && /^version[[:space:]]*=/ {
            gsub(/^[^"]*"|".*$/, "")
            print
            exit
        }
    ' <<<"$cargo_toml"
)"

if ! [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "error: expected Cargo.toml [package] version in MAJOR.MINOR.PATCH format, got '${version}'" >&2
    exit 1
fi

target_tag="v${version}"

tags="$(git tag -l 'v*')"
if [ -n "$remote" ]; then
    remote_tags="$(
        git ls-remote --tags "$remote" 'refs/tags/v*' \
            | awk '{print $2}' \
            | sed 's|^refs/tags/||; s|\^{}$||'
    )"
    tags="$(printf '%s\n%s\n' "$tags" "$remote_tags" | awk 'NF' | sort -u)"
fi

if printf '%s\n' "$tags" | grep -Fxq "$target_tag"; then
    echo "error: version ${target_tag} already exists as a git tag. Bump [package] version in Cargo.toml before pushing to main." >&2
    exit 1
fi

latest_tag="$(
    printf '%s\n' "$tags" \
        | awk '/^v[0-9]+\.[0-9]+\.[0-9]+$/ {
            v = substr($0, 2)
            split(v, p, ".")
            printf "%010d.%010d.%010d %s\n", p[1], p[2], p[3], $0
        }' \
        | sort \
        | tail -n 1 \
        | awk '{print $2}'
)"

if [ -n "$latest_tag" ]; then
    latest_ver="${latest_tag#v}"
    is_newer="$(
        awk -v cur="$version" -v prev="$latest_ver" 'BEGIN {
            split(cur, c, ".")
            split(prev, p, ".")
            for (i = 1; i <= 3; i++) {
                if ((c[i] + 0) > (p[i] + 0)) { print "1"; exit }
                if ((c[i] + 0) < (p[i] + 0)) { print "0"; exit }
            }
            print "0"
        }'
    )"
    if [ "$is_newer" != "1" ]; then
        echo "error: version ${target_tag} must be strictly greater than latest release ${latest_tag}. Bump [package] version in Cargo.toml before pushing to main." >&2
        exit 1
    fi
fi

if [ "$print_version" = "1" ]; then
    printf '%s\n' "$version"
else
    echo "Version ${target_tag} is valid (latest release: ${latest_tag:-none})."
fi
