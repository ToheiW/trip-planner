use std::io;
use std::process::ExitCode;

use trip_planner_core::vault::VaultService;
use trip_planner_mcp::config::{resolve_from_process_env, usage_text, CliAction};
use trip_planner_mcp::server::{McpServer, SERVER_NAME, SERVER_VERSION};

fn main() -> ExitCode {
    let action = match resolve_from_process_env() {
        Ok(action) => action,
        Err(err) => {
            eprintln!("error: {err}\n\n{}", usage_text());
            return ExitCode::FAILURE;
        }
    };

    match action {
        CliAction::Help => {
            eprint!("{}", usage_text());
            ExitCode::SUCCESS
        }
        CliAction::Version => {
            eprintln!("{SERVER_NAME} {SERVER_VERSION}");
            ExitCode::SUCCESS
        }
        CliAction::Run { vault_root } => {
            let vault = match VaultService::open(vault_root) {
                Ok(vault) => vault,
                Err(err) => {
                    eprintln!("Failed to open Trip Planner Vault: {err}");
                    return ExitCode::FAILURE;
                }
            };
            let server = McpServer::new(vault);
            let stdin = io::stdin();
            let stdout = io::stdout();
            if let Err(err) = server.run_stdio(stdin.lock(), stdout.lock()) {
                eprintln!("MCP stdio transport error: {err}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
    }
}
