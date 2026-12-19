#!/usr/bin/env python3
"""Build the WebAssembly module and copy it into the JavaScript package."""

from __future__ import annotations

import hashlib
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "wasm32-unknown-unknown"
ARTIFACT = ROOT / "target" / TARGET / "release" / "bible_wasm.wasm"
DESTINATION = ROOT / "wasm" / "bible_wasm_bg.wasm"


def main() -> int:
    command = [
        "cargo",
        "build",
        "--package",
        "bible-wasm",
        "--target",
        TARGET,
        "--release",
        "--locked",
    ]
    result = subprocess.run(command, cwd=ROOT, check=False)
    if result.returncode != 0:
        print(
            "error: WebAssembly build failed. Install the target with "
            "`rustup target add wasm32-unknown-unknown` and retry.",
            file=sys.stderr,
        )
        return result.returncode

    DESTINATION.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ARTIFACT, DESTINATION)
    data = DESTINATION.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    print(
        f"built wasm/bible_wasm_bg.wasm: {len(data):,} bytes, sha256={digest}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
