import subprocess
import sys
from pathlib import Path


def main() -> int:
    files = [f for f in sys.argv[1:] if f.endswith(".py")]
    if not files:
        return 0

    root = Path(__file__).resolve().parent
    bin_path = root / "bin" / "pydantic-guard-core"

    if not bin_path.exists():
        print("pydantic-guard: Rust binary not found", file=sys.stderr)
        return 2

    result = subprocess.run(
        [str(bin_path), *files],
        text=True,
    )
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
