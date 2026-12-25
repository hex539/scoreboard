fn main() -> Result<(), Box<dyn std::error::Error>> {
    // On Linux systems with runtime libfontconfig/libfreetype but without -dev
    // unversioned .so symlinks, create local symlinks in OUT_DIR so linking works.
    #[cfg(target_os = "linux")]
    {
        use std::path::PathBuf;
        let out_dir = PathBuf::from(std::env::var("OUT_DIR")?);
        let sys_lib = PathBuf::from("/usr/lib/x86_64-linux-gnu");
        let mut added_search = false;
        for (link_name, versioned) in [
            ("libfontconfig.so", "libfontconfig.so.1"),
            ("libfreetype.so", "libfreetype.so.6"),
        ] {
            if !sys_lib.join(link_name).exists() && sys_lib.join(versioned).exists() {
                let target = out_dir.join(link_name);
                let _ = std::fs::remove_file(&target);
                std::os::unix::fs::symlink(sys_lib.join(versioned), &target)?;
                added_search = true;
            }
        }
        if added_search {
            println!("cargo:rustc-link-search=native={}", out_dir.display());
        }
    }
    Ok(())
}
