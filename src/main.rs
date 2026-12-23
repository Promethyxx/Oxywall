use std::process::ExitCode;

fn main() -> ExitCode {
    let result = if std::env::args().nth(1).as_deref() == Some("--rotate") {
        oxywall_and::rotate().map_err(|e| format!("{e:#}"))
    } else {
        oxywall_and::run().map_err(|e| e.to_string())
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
