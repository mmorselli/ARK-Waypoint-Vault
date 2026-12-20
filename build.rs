use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // An original navigation pointer, shared by the window and executable.
    let mut rgba = Vec::new();
    for row in 0..64 {
        for col in 0..64 {
            let (x, y) = ((col as f32 - 31.5).abs(), row as f32);
            let edge = (x - 19.).max(0.).hypot(((y - 31.5).abs() - 19.).max(0.));
            let pixel = if edge > 13. {
                [0u8; 4]
            } else if x <= (y - 8.) * 0.45 && y <= 44. + x * 0.53 {
                if col < 32 {
                    [81, 241, 222, 255]
                } else {
                    [24, 185, 183, 255]
                }
            } else {
                [15, 30, 42, 255]
            };
            rgba.extend(pixel);
        }
    }
    fs::write(out.join("icon.rgba"), &rgba).unwrap();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut ico = vec![0, 0, 1, 0, 1, 0, 64, 64, 0, 0, 1, 0, 32, 0];
        let size: u32 = 64 * 64 * 4 + 64 * 8;
        ico.extend((40 + size).to_le_bytes());
        ico.extend(22u32.to_le_bytes());
        for v in [40, 64, 128, 0x200001, 0, size, 0, 0, 0, 0] {
            ico.extend(v.to_le_bytes());
        }
        for row in rgba.as_chunks::<256>().0.iter().rev() {
            for p in row.as_chunks::<4>().0 {
                ico.extend([p[2], p[1], p[0], p[3]]);
            }
        }
        ico.extend([0; 64 * 8]);
        let path = out.join("vault.ico");
        fs::write(&path, ico).unwrap();
        winresource::WindowsResource::new()
            .set_icon(path.to_str().unwrap())
            .set("ProductName", "Waypoint Vault")
            .set(
                "FileDescription",
                "Waypoint Vault for ARK Survival Ascended",
            )
            .compile()
            .unwrap();
    }
}
