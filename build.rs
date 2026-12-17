fn main() {
    // En Windows incrusta el ícono en Tinta.exe.
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("Resources/Tinta.ico");
        res.compile().expect("no se pudo incrustar el ícono");
    }
}
