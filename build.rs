use std::env;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Use the vendored, build-from-source protoc so this crate compiles on an
    // air-gapped build host that has no system `protobuf-compiler` package.
    std::env::set_var("PROTOC", protobuf_src::protoc());

    let proto_root = PathBuf::from("proto");
    let protos = [
        "rheinmetall/tactical_api/v0/service_types.proto",
        "rheinmetall/tactical_api/v0/types.proto",
        "rheinmetall/tactical_api/v0/situation_object_locations.proto",
        "rheinmetall/tactical_api/v0/situation_object_types.proto",
        "rheinmetall/tactical_api/v0/situation_object_updates.proto",
        "rheinmetall/tactical_api/v0/situation_service.proto",
    ]
    .map(|p| proto_root.join(p));

    let out_dir = PathBuf::from(env::var("OUT_DIR")?);

    tonic_build::configure()
        .build_server(false)
        .build_client(true)
        .out_dir(&out_dir)
        // The wire format already models optionality via oneof/wrapper types,
        // so we don't need prost's `Option<T>` wrapping on top of that for
        // plain scalars - keep generated structs close to the .proto shape.
        .compile_protos(&protos, &[proto_root])?;

    for proto in &protos {
        println!("cargo:rerun-if-changed={}", proto.display());
    }

    Ok(())
}
