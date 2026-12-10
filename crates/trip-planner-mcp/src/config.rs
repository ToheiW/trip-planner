use std::path::PathBuf;

use trip_planner_core::vault::{absolutize_path, expand_tilde_path, VaultError, VaultService};

pub const VAULT_ROOT_ENV_VAR: &str = "TRIP_PLANNER_VAULT_ROOT";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    Run { vault_root: PathBuf },
    Help,
    Version,
}

pub fn usage_text() -> String {
    format!(
        "trip-planner-mcp {}\n\n\
         Standalone stdio MCP server for Trip Planner.\n\n\
         USAGE:\n\
         \ttrip-planner-mcp [--vault <path>]\n\n\
         OPTIONS:\n\
         \t--vault <path>    Path to the Trip Planner Vault directory (overrides {VAULT_ROOT_ENV_VAR} and ~/TripVault)\n\
         \t-h, --help        Print help information\n\
         \t-V, --version     Print version information\n",
        env!("CARGO_PKG_VERSION")
    )
}

pub fn resolve_from_process_env() -> Result<CliAction, String> {
    parse_cli_and_resolve_vault_root(
        std::env::args(),
        |key| std::env::var(key).ok(),
        VaultService::default_vault_root,
    )
}

fn normalize_vault_root_input(raw: &str) -> Result<PathBuf, String> {
    let expanded = expand_tilde_path(raw).map_err(|err| err.to_string())?;
    absolutize_path(expanded).map_err(|err| err.to_string())
}

pub fn parse_cli_and_resolve_vault_root<I, S, FEnv, FDefault>(
    args: I,
    env_lookup: FEnv,
    default_vault_root: FDefault,
) -> Result<CliAction, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
    FEnv: Fn(&str) -> Option<String>,
    FDefault: FnOnce() -> Result<PathBuf, VaultError>,
{
    let mut iter = args.into_iter().skip(1);
    let mut cli_vault: Option<PathBuf> = None;

    while let Some(raw) = iter.next() {
        let arg = raw.as_ref();
        match arg {
            "-h" | "--help" => return Ok(CliAction::Help),
            "-V" | "--version" => return Ok(CliAction::Version),
            "--vault" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "Missing path after --vault".to_string())?;
                let trimmed = value.as_ref().trim();
                if trimmed.is_empty() {
                    return Err("--vault path cannot be empty".to_string());
                }
                cli_vault = Some(normalize_vault_root_input(trimmed)?);
            }
            _ if arg.starts_with("--vault=") => {
                let trimmed = arg.trim_start_matches("--vault=").trim();
                if trimmed.is_empty() {
                    return Err("--vault path cannot be empty".to_string());
                }
                cli_vault = Some(normalize_vault_root_input(trimmed)?);
            }
            unknown => {
                return Err(format!("Unknown argument: {unknown}"));
            }
        }
    }

    if let Some(vault_root) = cli_vault {
        return Ok(CliAction::Run { vault_root });
    }

    if let Some(env_path) = env_lookup(VAULT_ROOT_ENV_VAR)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        return Ok(CliAction::Run {
            vault_root: normalize_vault_root_input(&env_path)?,
        });
    }

    let vault_root = default_vault_root()
        .and_then(absolutize_path)
        .map_err(|err| err.to_string())?;
    Ok(CliAction::Run { vault_root })
}
