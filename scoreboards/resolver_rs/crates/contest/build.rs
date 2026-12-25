use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let repo_root = manifest_dir
        .ancestors()
        .nth(4)
        .ok_or("failed to locate repository root")?;

    let protos = [
        repo_root.join("api/clics/proto/clics_container.proto"),
        repo_root.join("api/clics/proto/clics_v1.proto"),
        repo_root.join("api/clics/proto/clics_v2026_01.proto"),
    ];

    for proto in &protos {
        println!("cargo:rerun-if-changed={}", proto.display());
    }
    println!(
        "cargo:rerun-if-changed={}",
        repo_root.join("api/clics/proto/annotations.proto").display()
    );

    prost_build::Config::new().compile_protos(&protos, &[repo_root])?;
    Ok(())
}
