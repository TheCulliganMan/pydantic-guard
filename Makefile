.PHONY: build

build:
	cargo build --release -p pydantic-guard-core
	mkdir -p src/pydantic_guard/bin
	cp target/release/pydantic-guard-core src/pydantic_guard/bin/pydantic-guard-core
	chmod +x src/pydantic_guard/bin/pydantic-guard-core
