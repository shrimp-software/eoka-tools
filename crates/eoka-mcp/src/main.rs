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
async fn main() -> anyhow::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.as_slice() {
        [] => eoka_mcp::run_server().await,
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
