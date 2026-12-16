#!/bin/sh
#
# merkv — a dependency is a decision, and the list of them is closed.
#
# Constitution, principle XII: every package from a package manager is received
# with distrust. The direct dependencies of the manifest are a closed list, one
# per section, written below by name: adding one fails this contract until its
# name is added here on purpose, in a diff a reviewer reads, and a name left
# here after its dependency went fails it too. A dependency comes from
# crates.io with a version: never from git, another registry or a path, never
# under another name, and no manifest patches or replaces a package: merkv is
# built on from crates.io, which carries no workspace's patches. No
# random-number crate is a dependency: merkv draws no random number. The locked
# packages have a ceiling, and lowering it is a security goal.
#
# Before it reads the repository it proves itself on tests/fixtures/cargo-deps/:
# good/ passes, and bad/ is refused on exactly the lines and rules bad.expect
# lists, each offence as <manifest>:<line>:<rule>.
#
#   sh tests/contracts/cargo-deps.sh
#
# One line per check; exits non-zero when any check fails.

set -eu

repo="$(cd "$(dirname "$0")/../.." && pwd)"
fixtures="$repo/tests/fixtures/cargo-deps"
failures=0

# The closed lists of crates/merkv/Cargo.toml, one per section; each name's
# reason is beside it in the manifest, and its audit status in the research of
# the feature that brought it (specs/002-collections/features/
# 001-local-collections/research.md). The tests need no crate of their own.
merkv_dependencies="ed25519-dalek blake3 redb tokio thiserror"
merkv_build=""
merkv_dev=""

# The workspace's own manifest declares no dependency.
workspace_dependencies=""

# Held to the exact version that passed its check: none yet.
pins=""

# Random-number crates, refused wherever they appear.
random="rand rand_core rand_chacha rand_xorshift fastrand oorandom getrandom"

# The locked packages: today's count is the ceiling, raised only on purpose.
# 38 since 0.1: merkv itself, its five direct dependencies, and what they pull
# in — curve25519-dalek and the hashes under ed25519-dalek, the C build of
# blake3 (cc), tokio with its macros.
ceiling=38

# The releases reviewed, below which no locked package may fall: none yet.
floors=""

check() {
	if [ "$2" = ok ]; then
		printf '  ok  %s\n' "$1"
	else
		printf 'FAIL  %s — %s\n' "$1" "$2"
		failures=$((failures + 1))
	fi
}

# Every offence of the manifest $1/$2 against the closed lists $3 (dependencies),
# $4 (build-dependencies) and $5 (dev-dependencies), as <manifest>:<line>:<rule>.
offences() {
	awk -v file="$2" -v deps="$3" -v build="$4" -v dev="$5" -v pins="$pins" -v random="$random" '
		function listed(name, list) { return index(" " list " ", " " name " ") > 0 }
		function report(rule) { print file ":" NR ":" rule }
		BEGIN {
			gsub(/[[:space:]]+/, " ", deps); gsub(/[[:space:]]+/, " ", build); gsub(/[[:space:]]+/, " ", dev)
			n = split(pins, pinned, " ")
			for (k = 1; k <= n; k++) { split(pinned[k], part, "@"); pin[part[1]] = part[2] }
		}
		/^[[:space:]]*#/ { next }
		/^[[:space:]]*\[/ {
			section = $0
			gsub(/[[:space:]]/, "", section)
			list = ""; table = ""
			if (section ~ /^\[(patch|replace)/) { report("patch"); section = "" }
			else if (section ~ /^\[(target\..*\.)?dependencies\]$/ || section == "[workspace.dependencies]") list = deps
			else if (section ~ /^\[(target\..*\.)?build-dependencies\]$/) list = build
			else if (section ~ /^\[(target\..*\.)?dev-dependencies\]$/) list = dev
			else if (match(section, /^\[(target\..*\.)?(dependencies|build-dependencies|dev-dependencies)\.[A-Za-z0-9_-]+\]$/)) {
				table = section; sub(/\]$/, "", table); sub(/^.*\./, "", table)
				kind = section
				list = (kind ~ /build-dependencies/) ? build : (kind ~ /dev-dependencies/) ? dev : deps
				judge(table, "")
			}
			inlist = (list != "" || section ~ /dependencies/) && table == ""
			next
		}
		inlist && /^[[:space:]]*[A-Za-z0-9_-]+[[:space:]]*=/ {
			name = $0; sub(/^[[:space:]]*/, "", name); sub(/[[:space:]]*=.*/, "", name)
			value = $0; sub(/^[^=]*=[[:space:]]*/, "", value)
			judge(name, value)
		}
		function judge(name, value) {
			if (listed(name, random)) report("random")
			else if (!listed(name, list)) report("unlisted")
			seen[name] = 1
			if (value ~ /(^|[{,[:space:]])(git|branch|rev|tag|registry)[[:space:]]*=/) report("source")
			if (value ~ /(^|[{,[:space:]])path[[:space:]]*=/) report("path")
			if (value ~ /(^|[{,[:space:]])package[[:space:]]*=/) report("rename")
			if (name in pin) {
				version = value
				if (version ~ /version[[:space:]]*=/) { sub(/.*version[[:space:]]*=[[:space:]]*"/, "", version) } else { sub(/^"/, "", version) }
				sub(/".*/, "", version)
				if (version != pin[name]) report("pin")
			}
		}
	' "$1/$2"
}

# Every name a closed list holds that no section of the manifest $1/$2 declares.
stale() {
	for name in $3; do
		grep -Eq "^[[:space:]]*${name}[[:space:]]*=|\\.${name}\\]" "$1/$2" || printf '%s:%s:stale\n' "$2" "$name"
	done
}

# The lock's packages under their floors, and the count against the ceiling.
lock_offences() {
	awk -v floors="$floors" -v ceiling="$ceiling" '
		function newer(a, b,    x, y, n, k) {
			n = split(a, x, "."); split(b, y, ".")
			for (k = 1; k <= 3; k++) { if (x[k] + 0 > y[k] + 0) return 1; if (x[k] + 0 < y[k] + 0) return 0 }
			return 1
		}
		BEGIN { n = split(floors, list, " "); for (k = 1; k <= n; k++) { split(list[k], part, "@"); floor[part[1]] = part[2] } }
		/^\[\[package\]\]/ { count++ }
		/^name = / { name = $3; gsub(/"/, "", name) }
		/^version = / { version = $3; gsub(/"/, "", version); if ((name in floor) && !newer(version, floor[name])) print "Cargo.lock:" name "@" version ":floor" }
		END { if (count > ceiling) print "Cargo.lock:" count ":ceiling" }
	' "$1"
}

# First the check itself.
found="$(offences "$fixtures/good" Cargo.toml "blake3 redb tokio" "" "" | tr '\n' ' ')"
if [ -z "$found" ]; then check "the fixture good/ passes" ok; else check "the fixture good/ passes" "refused on: $found"; fi

found="$(offences "$fixtures/bad" Cargo.toml "blake3 redb tokio" "" "" | tr '\n' ' ')"
expected="$(tr '\n' ' ' <"$fixtures/bad.expect")"
if [ "$found" = "$expected" ]; then
	check "the fixture bad/ is refused on the lines and rules bad.expect lists" ok
else
	check "the fixture bad/ is refused on the lines and rules bad.expect lists" "refused on: $found; expected: $expected"
fi

# Then the repository.
manifest="crates/merkv/Cargo.toml"
found="$( { offences "$repo" "$manifest" "$merkv_dependencies" "$merkv_build" "$merkv_dev"; stale "$repo" "$manifest" "$merkv_dependencies $merkv_build $merkv_dev"; } | tr '\n' ' ')"
if [ -z "$found" ]; then check "every dependency of merkv is on its closed list, from crates.io" ok; else check "every dependency of merkv is on its closed list, from crates.io" "$found"; fi

found="$(offences "$repo" Cargo.toml "$workspace_dependencies" "" "" | tr '\n' ' ')"
if [ -z "$found" ]; then check "the workspace's manifest declares no dependency and patches nothing" ok; else check "the workspace's manifest declares no dependency and patches nothing" "$found"; fi

found="$(lock_offences "$repo/Cargo.lock" | tr '\n' ' ')"
if [ -z "$found" ]; then check "the lock keeps under its ceiling of $ceiling packages" ok; else check "the lock keeps under its ceiling of $ceiling packages" "$found"; fi

[ "$failures" -eq 0 ] || exit 1
printf 'all checks passed\n'
