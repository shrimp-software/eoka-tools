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
        "Usage: eoka-mcp [--version | --help]\n       eoka-mcp home [--new-token] [--no-tunnel]\n\n\
         Serves eoka browser tools over MCP on stdin and stdout.\n\
         Register it with: claude mcp add eoka -- eoka-mcp\n\
         `eoka-mcp home` serves this machine's browser to remote agents (`eoka-mcp home --help`).\n\n\
         Environment:\n{variables}"
    )
}

fn main() -> anyhow::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.as_slice() {
        [] => tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?
            .block_on(eoka_mcp::run_server()),
        [command, rest @ ..] if command == "home" => {
            if rest.iter().any(|flag| flag == "--help" || flag == "-h") {
                print!("{}", eoka_mcp::home::USAGE);
                return Ok(());
            }
            let Some(options) = eoka_mcp::home::Options::parse(rest) else {
                eprint!("{}", eoka_mcp::home::USAGE);
                std::process::exit(2);
            };
            eoka_mcp::home::run(&options)
        }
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
