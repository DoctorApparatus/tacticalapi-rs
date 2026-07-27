# tacticalapi-rs

A trait-based Rust client for Rheinmetall's [TacticalAPI](https://github.com/Rheinmetall/tacticalapi),
the gRPC interface to a situational-awareness `Situation` service.

Not affiliated with Rheinmetall. Vendors the upstream `.proto` files
(EPL-2.0 OR BSD-3-Clause) under `proto/`, unmodified.

## Why trait-based

- **`client::SituationClient`** is a plain `async_trait`, independent of
  transport. Depend on `dyn SituationClient` in your own crates and swap
  native gRPC for grpc-web, or a mock, without touching call sites.
- **`client::grpc::GrpcSituationClient<T>`** is generic over
  `tonic::client::GrpcService<BoxBody>`, so it composes with whatever
  `tower` middleware you already run (mTLS, retry, auth headers, tracing).
- **`identity::ReporterContext`** decouples "who is making this change" from
  the call site - implement one per reporting service (a drone bridge, a
  classification pipeline, ...) rather than threading identity + timestamp
  through every function signature by hand.
- **`domain::property::FieldUpdate<T>`** makes the proto's three-state
  update semantics (untouched / cleared / set) a type instead of a
  convention you have to remember.

## Layout

```
proto/      vendored upstream .proto files (source of truth)
src/pb.rs   tonic_build-generated bindings over proto/
src/client/ SituationClient trait + GrpcSituationClient impl
src/domain/ ergonomic wrappers; fully implemented for `Symbol`
src/identity.rs, src/error.rs
examples/print_situation.rs
```

`domain` only implements the `Symbol` situation-object kind in full - the
one that matters for plotting a tracked object (e.g. a drone) on the map.
The other ten kinds (`ActionTask`, `ActionEvent`, `Route`,
`OrganizationUnit`, the document types) follow the exact same shape; add
them the same way `domain::symbol` does it as you need them, rather than
generating a few thousand lines of near-identical code up front.

## Build

Requires network access to crates.io during the *first* build (crate
downloads); after that, `protobuf-src` builds `protoc` from vendored source,
so no system `protobuf-compiler` package or further network access is
needed - relevant if this is going into an air-gapped build pipeline.

```sh
just check     # cargo check --all-features
just build     # cargo build --all-features
```

Pick a transport feature:

- `grpc` (default) - native HTTP/2, for service-to-service links inside a
  segment.
- `grpc-web` - matches the reference C# test client
  (`Grpc.Net.Client.Web`); needed if TacticalAPI is fronted by a gateway
  that only speaks grpc-web.

```toml
tacticalapi-rs = { path = "...", default-features = false, features = ["grpc-web"] }
```

## Status

Written against the `.proto` files as of the version vendored in `proto/`,
without a Rust toolchain available to compile-check it end to end. Run
`just check` first; expect the usual small fixups (a field rename, a
missed `Option` layer) rather than structural issues - the trait boundaries
and the `Symbol` conversion path are the parts to read closely, everything
else follows their shape.
