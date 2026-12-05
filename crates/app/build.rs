fn main() {
    // Ikona a údaje o verzii v .exe (Prieskumník, panel úloh).
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "XmlToCsv");
        res.set("FileDescription", "XML → CSV");
        res.compile().expect("Windows resources sa nedajú skompilovať");
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
