# Configuration

Configuration is read from `pyproject.toml` under `[tool.pydantic-guard]`.

```toml
[tool.pydantic-guard]
# Additional globs to skip (defaults already skip **/tests/** and **/migrations/**)
exclude = ["**/generated/**"]

# Disable rules entirely
ignore = ["PG002"]

# Set to false to include tests/ and migrations/
respect-default-excludes = true
```

## Options

| Key | Type | Default | Description |
| --- | ---- | ------- | ----------- |
| `exclude` | list[str] | `[]` | Glob patterns to skip. Applied in addition to default excludes. |
| `ignore` | list[str] | `[]` | Disable specific rules (e.g., `PG002`). |
| `respect-default-excludes` | bool | `true` | If `true`, skips `**/tests/**` and `**/migrations/**`. |

## Notes

- Rule ignores apply globally. Use `# noqa: PG001` to suppress a single line.
- Glob patterns use `**` to match across directories.
