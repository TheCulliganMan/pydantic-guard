# Rules

## PG001: TypedDict class definition

**Violation**

```python
from typing import TypedDict

class User(TypedDict):
    id: int
```

**Fix**

```python
from pydantic import BaseModel

class User(BaseModel):
    id: int
```

## PG002: dict/Dict used in annotations

**Violation**

```python
from typing import Dict

data: Dict[str, int]
```

**Fix**

```python
from pydantic import BaseModel

class User(BaseModel):
    id: int

user: User
```

## PG003: dict/Dict used in return annotations

**Violation**

```python
def build() -> dict[str, int]:
    return {"id": 1}
```

**Fix**

```python
from pydantic import BaseModel

class User(BaseModel):
    id: int

def build() -> User:
    return User(id=1)
```

## Suppressions

Use `# noqa: PG001` (or `PG002`, `PG003`) to suppress a single line.

```python
from typing import Dict

data: Dict[str, int]  # noqa: PG002
```
