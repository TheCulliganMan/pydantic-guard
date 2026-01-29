# Usage

## CLI

The CLI accepts file paths (pre-commit style) and exits with:

- `0` when no violations are found
- `1` when violations are found
- `2` on internal errors

```bash
pydantic-guard path/to/file.py
```

## Pre-commit

### Use the published hook

```yaml
repos:
  - repo: https://github.com/TheCulliganMan/pydantic-guard
    rev: v0.1.0
    hooks:
      - id: pydantic-guard
```

Note: installing from source requires a Rust toolchain to build the core binary. If you
don’t want Rust in your pre-commit environment, use the local hook instead.

### Use locally (development)

This runs the local CLI (useful when iterating on the rule set):

```yaml
repos:
  - repo: local
    hooks:
      - id: pydantic-guard
        name: Enforce Pydantic models over dicts
        entry: pydantic-guard
        language: system
        types: [python]
```

Ensure the Rust binary is built when using the local hook:

```bash
make build
```

## Rust core

Build the Rust binary and place it where the Python wrapper expects it:

```bash
make build
```

## Config file selection

By default, `pydantic-guard` searches for `pyproject.toml` starting at the current working directory and moving up.
You can override this with:

```bash
pydantic-guard --config /path/to/pyproject.toml path/to/file.py
```
