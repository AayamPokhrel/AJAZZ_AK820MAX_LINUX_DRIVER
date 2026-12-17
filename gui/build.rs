fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../assets/icons/ajazz-ak820-max.ico");
        if let Err(err) = res.compile() {
            panic!("Failed to compile Windows icon resource: {err}");
        }
    }
}
