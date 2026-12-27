fn main(){ println!("cargo:rustc-link-search=/opt/homebrew/opt/sdl3/lib"); println!("cargo:rustc-link-arg=-Wl,-rpath,/opt/homebrew/opt/sdl3/lib"); }
