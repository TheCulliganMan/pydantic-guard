# pydantic-guard

Opinionated linter enforcing Pydantic models over dict/TypedDict usage.

## Configuration

`pydantic-guard` reads configuration from `pyproject.toml` under `[tool.pydantic-guard]`.

```toml
[tool.pydantic-guard]
# Additional globs to skip (defaults already skip **/tests/** and **/migrations/**)
exclude = ["**/generated/**"]

# Disable rules entirely
ignore = ["PG002"]

# Set to false to include tests/ and migrations/
respect-default-excludes = true
```

## Rules

- `PG001` TypedDict class definition
- `PG002` `dict[...]` or `Dict[...]` in type annotations
- `PG003` return type annotated as `dict[...]`

## Docs

Docs are built with MkDocs and published to GitHub Pages via `.github/workflows/docs.yml`.

```bash
uv sync --group dev
uv run mkdocs serve
```

## Pre-commit

Use the published hook:

```yaml
repos:
  - repo: https://github.com/TheCulliganMan/pydantic-guard
    rev: v0.1.0
    hooks:
      - id: pydantic-guard
```

Note: installing from source requires a Rust toolchain to build the core binary. If you
don’t want Rust in your pre-commit environment, use the local hook instead.

Or run locally while developing:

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

Build the Rust binary before using the local hook:

```bash
make build
```

## Publishing

GitHub Actions publishes to PyPI on GitHub release publish (see `.github/workflows/publish.yml`).
Enable PyPI Trusted Publishing for the `pydantic-guard` project and point it at this repo, then
create a GitHub Release to trigger the upload.
