// Stand-in only for GitHub Actions. Never shipped or connected to a service.
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    assert_eq!(&args[..2], ["source", "add"]);
    assert_eq!(
        &args[3..],
        ["--type", "file", "-n", "fixture-123", "--json"]
    );
    let p = std::path::Path::new(&args[2]);
    assert!(std::fs::read_to_string(p).unwrap().contains("文档"));
    std::fs::write(p.with_extension("verified"), "ok").unwrap();
    println!("{{\"id\":\"mock\"}}");
}
