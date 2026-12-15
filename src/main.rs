use std::env;
use std::process::ExitCode;

use shortener::Shortener;

fn main() -> ExitCode {
    let urls: Vec<String> = env::args().skip(1).collect();

    if urls.is_empty() {
        eprintln!("usage: shortener <url>...");
        return ExitCode::FAILURE;
    }

    let mut shortener = Shortener::new();

    for url in &urls {
        let token = shortener.shorten(url);
        println!("{token}\t{url}");
    }

    ExitCode::SUCCESS
}
