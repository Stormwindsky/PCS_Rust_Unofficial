// SPDX-License-Identifier: MIT
// Copyright (C) 1982 Bill Budge; Copyright (C) 2026 Stormwindsky
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/icon.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // The icon is an optional, separately licensed asset (CC0). The source code
    // builds without it.
    let ico = match fs::canonicalize("assets/icon/icon.ico") {
        Ok(p) => p,
        Err(_) => return,
    };
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc = format!(
        "1 ICON \"{}\"\n1 VERSIONINFO\nFILEVERSION 0,1,0,0\nPRODUCTVERSION 0,1,0,0\nBEGIN\nBLOCK \"StringFileInfo\"\nBEGIN\nBLOCK \"040904b0\"\nBEGIN\nVALUE \"ProductName\", \"Pinball Construction Rust Edition Unofficial\"\nVALUE \"FileDescription\", \"Pinball Construction Rust Edition Unofficial\"\nVALUE \"LegalCopyright\", \"Copyright (C) 1982 Bill Budge; Rust port 2026 Stormwindsky (MIT)\"\nEND\nEND\nBLOCK \"VarFileInfo\"\nBEGIN\nVALUE \"Translation\", 0x409, 1200\nEND\nEND\n",
        ico.display().to_string().replace('\\', "/")
    );
    let rc_path = out.join("app.rc");
    fs::write(&rc_path, rc).unwrap();
    let obj = out.join("app_res.o");
    let tools = ["x86_64-w64-mingw32-windres", "windres"];
    for t in tools {
        if let Ok(st) = Command::new(t).args(["-O", "coff", "-i"]).arg(&rc_path).arg("-o").arg(&obj).status() {
            if st.success() {
                println!("cargo:rustc-link-arg-bins={}", obj.display());
                return;
            }
        }
    }
    println!("cargo:warning=windres not found: icon not embedded");
}
