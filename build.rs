fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Roventis Agent");
        res.set("FileDescription", "Roventis Agent — local AI agent");
        res.set("CompanyName", "Roventis Technologies");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icon embed failed: {e}");
        }
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
