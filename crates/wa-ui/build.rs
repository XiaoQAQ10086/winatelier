fn main() {
    println!("cargo:rerun-if-changed=assets/winatelier.rc");
    println!("cargo:rerun-if-changed=assets/winatelier-admin.rc");
    println!("cargo:rerun-if-changed=assets/winatelier.ico");
    println!("cargo:rerun-if-changed=assets/winatelier.manifest");

    // Embed `winatelier.ico` as PE resource 1 (`gpui` already embeds its own
    // DPI-aware MANIFEST #1, so compiling a second MANIFEST resource in `.rc`
    // triggers CVTRES CVT1100; release elevation manifest is merged via `mt.exe`).
    embed_resource::compile("assets/winatelier.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("embed winatelier.ico resource");

    // Export `RTSSHooksCompatibility = 0` (defined in `wa-win`) from the final
    // winatelier.exe PE export table so RivaTuner Statistics Server (MSI
    // Afterburner) skips automatic OSD overlay injection into our wgpu window.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        println!("cargo:rustc-link-arg-bin=winatelier=/INCLUDE:RTSSHooksCompatibility");
        println!("cargo:rustc-link-arg-bin=winatelier=/EXPORT:RTSSHooksCompatibility,DATA");
    }
}
