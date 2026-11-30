fn main() {
    println!("cargo:rerun-if-changed=assets/mindle.ico");
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/mindle.ico");
        res.set("ProductName", "Mindle");
        res.set("FileDescription", "Mindle - a calm to-do mindmap, idea board and notes app");
        res.set("CompanyName", "Mindle");
        res.set("InternalName", "Mindle");
        res.set("OriginalFilename", "Mindle.exe");
        res.set("LegalCopyright", "Copyright (c) 2026 Mindle");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Windows resources were not compiled: {err}");
        }
    }
}
