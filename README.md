# xmip-core-contract-openapi

OpenAPI content contract: a sound description always, 3.x or 2.0 in JSON (JavaScript Object Notation), every reference landing; defining a bound operation when a Location names one. A technology of [xmip-core-contract](https://github.com/xmip-io/xmip-core-contract).

Each departure names where it is as a JSON Pointer into the description
(`/paths/~1orders/post`), and a `$ref` is percent-decoded before it is one,
both through `xmip-core-contract`. A description in YAML (YAML Ain't Markup
Language) is not read yet,
and the schemas inside are the json-schema contract's.

## The declaration

`src/declaration.rs`: `SETTINGS`, `reference`, the operation a description
must define, and `NAME`, `openapi`, the word a Validate step's `format`
names it by ([Adding a
contract](../doc/adding-a-contract.md#the-declaration)).

## Verification

The included workflow is manual-only and calls the versioned shared workflow at
`xmip-io/.github@v1`.
