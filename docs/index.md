# pydantic-guard

`pydantic-guard` is an opinionated linter that enforces one rule: **use Pydantic models instead of `dict` or `TypedDict` for domain data**.

It is designed for pre-commit usage and consists of:

- A fast Rust core that parses Python ASTs.
- A Python wrapper that makes it easy to use in `pre-commit`.

## Quickstart

```bash
uv sync
make build
pre-commit install
pre-commit run --all-files
```

## Example violation

```python
from typing import TypedDict

class User(TypedDict):
    id: int
```

Output (example):

```
path/to/file.py:3:1 PG001 Do not use TypedDict for domain data; use a Pydantic model instead. Fix: Replace TypedDict with BaseModel. Example: from pydantic import BaseModel; class User(BaseModel): id: int
```

## Example fix

```python
from pydantic import BaseModel

class User(BaseModel):
    id: int
```
