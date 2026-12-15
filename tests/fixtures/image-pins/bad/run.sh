#!/bin/sh
# Fixture: every image named here is refused.
set -eu
base="docker.io/library/alpine:latest"
podman run --rm alpine:3.22 true
podman pull docker.io/koalaman/shellcheck:stable
podman run --rm --network none \
	--volume "$PWD:/work:ro" \
	"$base" true
podman run --rm "$1" true
podman build --tag docker.io/me/thing:1.0 .
podman run --rm --sometimes value docker.io/library/alpine:3.22 true
podman create quay.io/podman/stable
