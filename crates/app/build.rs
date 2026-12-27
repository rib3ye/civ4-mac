fn main(){ println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks"); println!("cargo:rustc-link-arg=-Wl,-rpath,/opt/homebrew/opt/sdl3/lib"); }
