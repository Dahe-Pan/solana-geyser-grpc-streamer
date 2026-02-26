// Required to compile the gRPC Protobuf definitions during cargo build
fn main() -> Result<(), Box<dyn std::error::Error>> {
    tonic_build::compile_protos("proto/geyser.proto")?;
    Ok(())
}