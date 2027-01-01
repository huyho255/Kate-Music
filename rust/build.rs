use std::{env, fs, path::PathBuf, process::Command};
fn attr<'a>(s: &'a str, k: &str) -> Option<&'a str> {
    s.split_once(&format!("android:{k}=\""))?
        .1
        .split('"')
        .next()
}
fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let res = "../app/src/main/res";
    println!("cargo:rerun-if-changed=build.rs");
    for (name, source, size) in [
        ("portrait", "kate_portrait", 512),
        ("mark", "ic_mochy_mark", 128),
    ] {
        let file = format!("{res}/drawable-nodpi/{source}.png");
        println!("cargo:rerun-if-changed={file}");
        let status = Command::new("convert")
            .args([
                &file,
                "-resize",
                &format!("{size}x{size}"),
                "-depth",
                "8",
                &format!("rgba:{}/{name}", out.display()),
            ])
            .status()
            .unwrap();
        assert!(status.success());
    }
    for name in ["home", "home_filled", "lib", "lib_fill", "search"] {
        let path = format!("{res}/raw/{name}.svg");
        println!("cargo:rerun-if-changed={path}");
        let png = out.join(format!("{name}.png"));
        assert!(Command::new("rsvg-convert")
            .args(["-w", "144", "-h", "144", "-o"])
            .arg(&png)
            .arg(path)
            .status()
            .unwrap()
            .success());
        assert!(Command::new("convert")
            .arg(png)
            .args([
                "-resize",
                "72x72!",
                "-alpha",
                "extract",
                "-depth",
                "8",
                &format!("gray:{}/{name}", out.display())
            ])
            .status()
            .unwrap()
            .success());
    }
    for name in [
        "home_fill",
        "nav_mochy_filled",
        "nav_mochy_outline",
        "person",
        "search_outline",
        "library_fill",
        "lyrics",
        "equalizer",
        "play",
        "pause",
        "skip_previous",
        "skip_next",
        "shuffle",
        "repeat",
        "add",
        "favorite",
        "favorite_border",
        "arrow_forward",
        "arrow_back",
        "music_note",
    ] {
        let file = format!("{res}/drawable/{name}.xml");
        println!("cargo:rerun-if-changed={file}");
        let xml = fs::read_to_string(file).unwrap();
        let w = attr(&xml, "viewportWidth").unwrap();
        let h = attr(&xml, "viewportHeight").unwrap();
        let mut svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144" viewBox="0 0 {w} {h}">"#
        );
        let tx = attr(&xml, "translateX").unwrap_or("0");
        let ty = attr(&xml, "translateY").unwrap_or("0");
        let sx = attr(&xml, "scaleX").unwrap_or("1");
        let sy = attr(&xml, "scaleY").unwrap_or("1");
        svg.push_str(&format!(
            r#"<g transform="translate({tx},{ty}) scale({sx},{sy})">"#
        ));
        for path in xml.split("<path").skip(1) {
            let path = path.split('>').next().unwrap();
            let d = attr(path, "pathData").unwrap();
            let fill = if attr(path, "fillColor").unwrap_or("#00000000") == "#00000000" {
                "none"
            } else {
                "white"
            };
            let stroke = attr(path, "strokeWidth").unwrap_or("0");
            svg.push_str(&format!(
                r#"<path fill="{fill}" stroke="white" stroke-width="{stroke}" stroke-linecap="round" fill-rule="evenodd" d="{d}"/>"#
            ));
        }
        svg.push_str("</g></svg>");
        let source = out.join(format!("{name}.svg"));
        fs::write(&source, svg).unwrap();
        let png = out.join(format!("{name}.png"));
        assert!(Command::new("rsvg-convert")
            .arg("-o")
            .arg(&png)
            .arg(source)
            .status()
            .unwrap()
            .success());
        assert!(Command::new("convert")
            .arg(png)
            .args([
                "-resize",
                "72x72!",
                "-alpha",
                "extract",
                "-depth",
                "8",
                &format!("gray:{}/{name}", out.display())
            ])
            .status()
            .unwrap()
            .success());
    }
}
