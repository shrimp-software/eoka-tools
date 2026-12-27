fn usage() -> String {
    let variables: String = eoka_protocol::env::ALL
        .iter()
        .filter(|variable| {
            variable
                .read_by
                .iter()
                .any(|reader| matches!(*reader, "eoka-mcp" | "eoka-server"))
        })
        .map(|variable| format!("  {:<28} {}\n", variable.name, variable.description))
        .collect();
    format!(
        "Usage: eoka-mcp [--version | --help]\n\n\
         Serves eoka browser tools over MCP on stdin and stdout.\n\
         Register it with: claude mcp add eoka -- eoka-mcp\n\n\
         Environment:\n{variables}"
    )
}

#[tokio::main]
pub async fn main() -> anyhow::Result<()> {
    if let Some(directory) = eoka_server::engine::shared_chrome::host_directory_argument() {
        return eoka_server::engine::shared_chrome::run_host(&directory).await;
    }
    if let Ok(program) = std::env::current_exe() {
        eoka_server::engine::shared_chrome::host_from(program);
    }
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.as_slice() {
        [] => crate::run_server().await,
        [flag] if flag == "--version" => {
            println!("eoka-mcp {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [flag] if flag == "--help" || flag == "-h" => {
            print!("{}", usage());
            Ok(())
        }
        _ => {
            eprint!("{}", usage());
            std::process::exit(2);
        }
    }
}
