fn main() {
    // Help > About > Licences shows the file that tools/third-party-licenses.py writes; a release names it in ARGOS_LICENSES.
    println!("cargo:rerun-if-env-changed=ARGOS_LICENSES");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let licences = out.join("third-party-licenses.txt");
    match std::env::var("ARGOS_LICENSES") {
        Ok(path) if !path.is_empty() => {
            println!("cargo:rerun-if-changed={path}");
            std::fs::copy(&path, &licences).unwrap_or_else(|e| panic!("could not copy ARGOS_LICENSES ({path}): {e}"));
        }
        _ => std::fs::write(
            &licences,
            "Built from source. The licences of the libraries: python3 tools/third-party-licenses.py\n",
        )
        .expect("could not write the licence placeholder"),
    }

    println!("cargo:rerun-if-changed=assets/icon/windows.rc");
    println!("cargo:rerun-if-changed=assets/icon/argos.ico");

    // Build scripts execute on the host. Resource compilation follows the target instead.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile_for("assets/icon/windows.rc", ["argos-app"], embed_resource::NONE)
            .manifest_required()
            .expect("could not embed Argos's Windows icon; install the Windows SDK resource compiler (rc.exe) or configure the resource compiler for the Windows target");
    }
}
