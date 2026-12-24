use std::{env, fs, path::PathBuf};
fn main() {
    link_resources(&PathBuf::from(env::var_os("OUT_DIR").unwrap()));
}
fn link_resources(out: &std::path::Path) {
    println!("cargo:rerun-if-changed=Tafla.rc");
    println!("cargo:rerun-if-changed=Tafla.ico");
    println!("cargo:rerun-if-env-changed=RC");
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
        .join("Windows Kits/10/bin");
    let rc = env::var_os("RC")
        .map(PathBuf::from)
        .or_else(|| {
            fs::read_dir(sdk)
                .ok()?
                .flatten()
                .map(|e| e.path().join("x64/rc.exe"))
                .filter(|p| p.is_file())
                .max()
        })
        .unwrap_or_else(|| "rc.exe".into());
    let res = out.join("Tafla.res");
    let status = std::process::Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg("Tafla.rc")
        .status()
        .expect("Install the Windows SDK or set RC to rc.exe");
    assert!(status.success(), "Failed to compile Tafla.rc");
    println!("cargo:rustc-link-arg-bin=Tafla={}", res.display());
}
