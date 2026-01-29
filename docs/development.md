# Development

## Build the Rust core

```bash
make build
```

## Run tests

```bash
cargo test -p pydantic-guard-core
```

## Run locally

```bash
pydantic-guard path/to/file.py
```

## Docs

Preview docs locally:

```bash
uv sync --group dev
uv run mkdocs serve
```

Build the static site:

```bash
uv run mkdocs build
```

## Pre-commit hooks

To test the hook locally:

```bash
make build
pre-commit run --all-files
```

## GitHub Pages

Docs are published from GitHub Actions to the `gh-pages` branch.
The workflow runs on pushes to `main` and on manual dispatch.
