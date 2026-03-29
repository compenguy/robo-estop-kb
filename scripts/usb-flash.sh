#!/usr/bin/env bash
# Cargo runner: ELF -> UF2 (elf2uf2-rs) -> picotool load -x
# Requires: elf2uf2-rs, picotool on PATH; device in BOOTSEL when loading UF2.
set -euo pipefail

if [[ $# -lt 1 ]]; then
    echo "usage: $0 <firmware.elf>"
    exit 1
fi

ELF_PATH="$1"
UF2_PATH="${ELF_PATH%.elf}.uf2"

elf2uf2-rs "${ELF_PATH}" "${UF2_PATH}"
picotool load -x "${UF2_PATH}"
