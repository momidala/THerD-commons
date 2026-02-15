# THerD Commons

Shared FlatBuffers protocol schema for THerD client-server communication.

## Overview

This repository contains the protocol definition (FlatBuffers schema) used by:
- THerD client (C implementation)
- THerD-Server (Rust implementation)

## Structure

- `schema/` - FlatBuffers schema files (.fbs)
- `docs/` - Protocol specification and evolution history
- `tests/` - Contract tests and golden files for regression
- `scripts/` - Code generation scripts for C and Rust

## Usage

Add as submodule to your project:

```bash
git submodule add https://github.com/momidala/THerD-commons.git
git submodule update --init
```

Generate code:

```bash
# C code generation
./scripts/generate-c.sh

# Rust code generation
./scripts/generate-rust.sh
```

## Testing

Run contract tests to verify cross-language compatibility:

```bash
cd tests/contract
./test-c.sh
./test-rust.sh
```

## Schema Evolution

Protocol changes must maintain backward compatibility. See `docs/PROTOCOL_SPEC.md` for versioning rules.

## License

MIT License - See LICENSE file for details.
