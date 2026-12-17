mod analyze;
mod audit;
mod commands;
mod lockfile;
mod manifest;
mod osv;
mod progress;
mod registry;
mod remediation;
mod render;
mod report;
mod search;

use clap::{Args, Parser, Subcommand, error::ErrorKind};

/// Exit code used when the analyzed package or any vulnerability is found by `audit`.
pub(crate) const EXIT_VULNERABILITIES_FOUND: i32 = 3;

#[derive(Parser)]
#[command(
    name = "pharos-cli",
    bin_name = "pharos-cli",
    author,
    version,
    about,
    override_usage = "pharos-cli trace <PACKAGE@VERSION> [OPTIONS]\n       pharos-cli audit [OPTIONS]",
    after_help = "Examples:\n  pharos-cli trace qs@6.13.0 --path .\n  pharos-cli trace qs@6.13.0 --recursive --json\n  pharos-cli audit --recursive",
    subcommand_negates_reqs = true,
    args_conflicts_with_subcommands = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    #[command(flatten)]
    legacy: LegacyArgs,
}

/// The deprecated bare form, `pharos-cli <PACKAGE@VERSION>`. It mirrors `trace`
/// and stays hidden from `--help` so that only the named commands are advertised.
#[derive(Args)]
struct LegacyArgs {
    #[arg(value_name = "PACKAGE@VERSION", required = true, hide = true)]
    package: Option<String>,

    #[arg(short, long, default_value = ".", hide = true)]
    path: String,

    #[arg(short, long, hide = true)]
    recursive: bool,

    #[arg(long, hide = true)]
    json: bool,

    #[arg(long, hide = true)]
    no_registry: bool,

    #[arg(long, value_name = "VERSION_OR_RANGE", hide = true)]
    fixed: Option<String>,

    #[arg(long, hide = true)]
    no_osv: bool,
}

impl LegacyArgs {
    fn into_trace_args(self) -> TraceArgs {
        TraceArgs {
            package: self.package.unwrap_or_default(),
            fixed: self.fixed,
            no_osv: self.no_osv,
            scan: ScanArgs {
                path: self.path,
                recursive: self.recursive,
                json: self.json,
                no_registry: self.no_registry,
            },
        }
    }
}

#[derive(Subcommand)]
enum Command {
    /// Find known vulnerabilities in lockfiles via OSV.dev and summarise them in a table.
    ///
    /// Sends package names and versions (never paths or file contents) to api.osv.dev.
    /// Use --exclude-scope for private packages.
    Audit(AuditArgs),

    /// Trace one package version: where it comes from, who owns it and how to fix it.
    ///
    /// Unless --fixed or --no-osv is given, sends the package name and version
    /// (never paths or file contents) to api.osv.dev to find the fixed version.
    Trace(TraceArgs),
}

#[derive(Args)]
pub(crate) struct TraceArgs {
    /// Package to search for in the format name@version (e.g. qs@6.13.0)
    #[arg(value_name = "PACKAGE@VERSION")]
    pub(crate) package: String,

    #[command(flatten)]
    pub(crate) scan: ScanArgs,

    /// Minimum fixed version or complete safe semver range (skips the OSV.dev lookup)
    #[arg(long, value_name = "VERSION_OR_RANGE")]
    pub(crate) fixed: Option<String>,

    /// Do not ask OSV.dev for this package's advisories and fixed version
    #[arg(long)]
    pub(crate) no_osv: bool,
}

#[derive(Args)]
pub(crate) struct AuditArgs {
    #[command(flatten)]
    pub(crate) scan: ScanArgs,

    /// Do not send packages from this npm scope to OSV.dev (repeatable, e.g. @mycompany)
    #[arg(long = "exclude-scope", value_name = "SCOPE")]
    pub(crate) exclude_scopes: Vec<String>,

    /// Also print every finding's advisories, dependency chains and remediation steps
    #[arg(long)]
    pub(crate) details: bool,
}

#[derive(Args)]
pub(crate) struct ScanArgs {
    /// Path to the project root
    #[arg(short, long, default_value = ".")]
    pub(crate) path: String,

    /// Search for lockfiles recursively in subdirectories
    #[arg(short, long, default_value = "false")]
    pub(crate) recursive: bool,

    /// Print machine-readable JSON output
    #[arg(long)]
    pub(crate) json: bool,

    /// Skip npm registry lookups and print dependency chains only
    #[arg(long)]
    pub(crate) no_registry: bool,
}

fn main() {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) if err.kind() == ErrorKind::MissingRequiredArgument => {
            eprintln!("error: missing package to analyze");
            eprintln!();
            eprintln!("Usage: pharos-cli trace <PACKAGE@VERSION> [OPTIONS]");
            eprintln!();
            eprintln!("Example:");
            eprintln!("  pharos-cli trace qs@6.13.0 --path .");
            eprintln!();
            eprintln!("For more information, try 'pharos-cli --help'.");
            std::process::exit(2);
        }
        Err(err) => err.exit(),
    };

    match cli.command {
        Some(Command::Audit(args)) => commands::audit::run(&args),
        Some(Command::Trace(args)) => commands::trace::run(&args),
        None => {
            let args = cli.legacy.into_trace_args();
            eprintln!(
                "note: 'pharos-cli {0}' is deprecated; use 'pharos-cli trace {0}'",
                args.package
            );
            commands::trace::run(&args);
        }
    }
}
