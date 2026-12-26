#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

if ! command -v elf2uf2-rs >/dev/null; then
    echo 'Install the UF2 converter with cargo install elf2uf2-rs --locked' >&2
    exit 1
fi

cargo firmware --target-dir target "$@"
elf2uf2-rs target/thumbv6m-none-eabi/release/pico-inky-ha target/pico-inky-ha.uf2
printf 'UF2 ready at %s/target/pico-inky-ha.uf2\n' "$PWD"
