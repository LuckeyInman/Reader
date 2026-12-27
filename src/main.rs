#![cfg_attr(windows, windows_subsystem = "windows")]
mod books;
#[cfg(windows)]
mod kindle;
#[cfg(windows)]
mod pdf;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|x| x == "--export") {
        if let Err(e) = batch(&args) {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    unsafe { ui::run() }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Reader requires Windows 10 or 11")
}

#[cfg(windows)]
fn batch(args: &[std::ffi::OsString]) -> books::Result<()> {
    use std::path::Path;
    if !(4..=5).contains(&args.len()) {
        return Err("Reader --export INPUT DIRECTORY [LIMIT]".into());
    }
    let path = std::path::absolute(&args[2])?;
    let limit = match args.get(4) {
        Some(n) => n.to_string_lossy().parse::<usize>()?,
        None => 80000,
    };
    if !(1000..=500000).contains(&limit) {
        return Err("分卷长度应为 1000 到 500000".into());
    }
    let text = match books::extension(&path).as_str() {
        _ if pdf::supported(&path) => {
            let _rt = pdf::Runtime::init()?;
            pdf::extract(&path, |_, _| true)?
        }
        "md" | "mdown" | "markdown" => books::read(&path)?,
        _ => books::markdown(&books::read(&path)?),
    };
    books::export(Path::new(&args[3]), &path, &text, limit)?;
    Ok(())
}
#[cfg(windows)]
mod http;
#[cfg(windows)]
mod online;
