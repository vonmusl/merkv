#!/bin/sh
#
# Fixture: every image named here is pulled with its registry and a version, or built here.
# A comment naming podman run alpine:latest is not a command.

set -eu

digest="0123456789ab"
image="localhost/fixture-test:$digest"
podman build --quiet --tag "$image" --file Containerfile . >/dev/null
podman build -t localhost/fixture-other:1 .
podman run --rm --network none \
	--volume "$PWD:/work:ro" --workdir /work \
	--env A=1 --timeout 60 \
	"$image" true
podman run --rm --pull=never docker.io/koalaman/shellcheck:v0.11.0 --version
podman pull --quiet quay.io/podman/stable:v5.4.2
podman create --name fixture registry.example.org:5000/tools/base:2.1-alpine
podman image exists "$image"
podman run --rm --env FLAGS="-C target-feature=+avx2" \
	docker.io/library/alpine:3.22 true

printf 'done\n'
