mod casing;
mod config;
mod llm;
mod scanner;
mod spinner;

use anyhow::Result;
use casing::Case;
use clap::Parser;
use config::{ApiBackend, Config};
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "burnish", about = "LLM-assisted file renaming")]
struct Cli {
    /// Folder to scan for files to rename
    path: Option<PathBuf>,

    /// Interactively set up the config file
    #[arg(long)]
    init: bool,

    /// Convert delimiters in filenames (e.g. underscores to hyphens). No AI needed.
    #[arg(long)]
    convert_delimiters: bool,

    /// Convert filename casing without AI (use with --case)
    #[arg(long)]
    convert_case: bool,

    /// Delimiter to find and replace when using --convert-delimiters
    #[arg(long, default_value = "_", requires = "convert_delimiters")]
    from_delimiter: String,

    /// Word delimiter for renamed files
    #[arg(long)]
    delimiter: Option<String>,

    /// Case style for filenames: lower, title, or upper
    #[arg(long, value_enum)]
    case: Option<Case>,

    /// LLM backend: anthropic or openai
    #[arg(long, value_enum)]
    api: Option<ApiBackend>,

    /// Model name
    #[arg(long)]
    model: Option<String>,

    /// Base URL for API (useful for Ollama, LM Studio, etc.)
    #[arg(long)]
    api_url: Option<String>,

    /// Number of filenames per LLM request
    #[arg(long)]
    batch_size: Option<usize>,

    /// Show suggestions without renaming
    #[arg(long)]
    dry_run: bool,

    /// Scan subdirectories recursively
    #[arg(long, short)]
    recursive: bool,
}

fn merge_config(cli: &Cli, mut config: Config) -> Config {
    if let Some(ref d) = cli.delimiter {
        config.delimiter = d.clone();
    }
    if let Some(ref a) = cli.api {
        config.api = a.clone();
    }
    if let Some(ref m) = cli.model {
        config.model = m.clone();
    }
    if cli.api_url.is_some() {
        config.api_url = cli.api_url.clone();
    }
    if let Some(b) = cli.batch_size {
        config.batch_size = b;
    }
    config
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.init {
        return config::init_config().await;
    }

    let path = cli
        .path
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("A folder path is required (or use --init to configure)"))?;

    if cli.convert_case {
        let config = config::load_config()?;
        let delimiter = cli.delimiter.as_deref().unwrap_or(&config.delimiter);
        let case = cli.case.as_ref().ok_or_else(|| {
            anyhow::anyhow!("--convert-case requires --case (lower, title, or upper)")
        })?;
        return apply_case_to_files(path, case, delimiter, cli.recursive, cli.dry_run);
    }

    if cli.convert_delimiters {
        let config = config::load_config()?;
        let to_delimiter = cli.delimiter.as_deref().unwrap_or(&config.delimiter);
        return convert_delimiters(
            path,
            &cli.from_delimiter,
            to_delimiter,
            cli.case.as_ref(),
            cli.recursive,
            cli.dry_run,
        );
    }

    let config = config::load_config()?;
    let config = merge_config(&cli, config);

    anyhow::ensure!(
        !config.api_key.is_empty(),
        "No API key configured. Run `burnish --init` to set up, \
         or set the ANTHROPIC_API_KEY / OPENAI_API_KEY environment variable"
    );
    anyhow::ensure!(config.batch_size > 0, "batch_size must be greater than 0");

    let candidates = scanner::scan_candidates(path, cli.recursive)?;
    if candidates.is_empty() {
        eprintln!("No candidate files found.");
        return Ok(());
    }
    eprintln!("Found {} candidate file(s).", candidates.len());

    let mut all_suggestions = Vec::new();
    let llm_result: Result<()> = {
        let spinner = spinner::Spinner::start();
        let result = async {
            for batch in candidates.chunks(config.batch_size) {
                let suggestions = llm::get_rename_suggestions(&config, batch).await?;
                all_suggestions.extend(suggestions);
            }
            Ok(())
        }
        .await;
        spinner.stop();
        result
    };
    llm_result?;

    // Apply case conversion to suggestions if requested
    if let Some(ref case) = cli.case {
        for s in &mut all_suggestions {
            s.renamed = casing::apply_case(&s.renamed, case, &config.delimiter);
        }
    }

    // Pair suggestions back with candidates, filter out no-ops
    let candidate_map: std::collections::HashMap<&str, &scanner::Candidate> = candidates
        .iter()
        .map(|c| (c.filename.as_str(), c))
        .collect();

    let mut renames: Vec<(PathBuf, PathBuf, String)> = Vec::new();
    for suggestion in all_suggestions {
        if suggestion.original == suggestion.renamed {
            continue;
        }
        if let Some(candidate) = candidate_map.get(suggestion.original.as_str()) {
            let new_path = candidate.path.with_file_name(&suggestion.renamed);
            let display = format!("{} -> {}", suggestion.original, suggestion.renamed);
            renames.push((candidate.path.clone(), new_path, display));
        }
    }

    if renames.is_empty() {
        eprintln!("No renames suggested.");
        return Ok(());
    }

    present_and_rename(&renames, cli.dry_run, "renames")?;
    Ok(())
}

fn apply_case_to_files(
    dir: &Path,
    case: &Case,
    delimiter: &str,
    recursive: bool,
    dry_run: bool,
) -> Result<()> {
    let entries = collect_files(dir, recursive)?;

    let mut renames: Vec<(PathBuf, PathBuf, String)> = Vec::new();
    for path in &entries {
        let filename = path
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_default();

        let new_name = casing::apply_case(&filename, case, delimiter);
        if new_name != filename {
            let new_path = path.with_file_name(&new_name);
            let display = format!("{filename} -> {new_name}");
            renames.push((path.clone(), new_path, display));
        }
    }

    if renames.is_empty() {
        eprintln!("No files need case conversion.");
        return Ok(());
    }

    present_and_rename(&renames, dry_run, "case conversions")
}

fn convert_delimiters(
    dir: &Path,
    from: &str,
    to: &str,
    case: Option<&Case>,
    recursive: bool,
    dry_run: bool,
) -> Result<()> {
    let entries = collect_files(dir, recursive)?;

    let mut renames: Vec<(PathBuf, PathBuf, String)> = Vec::new();
    for path in &entries {
        let filename = path
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_default();

        let file_path = Path::new(&filename);
        let stem = file_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let ext = file_path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();

        if stem.contains(from) {
            let new_stem = stem.replace(from, to);
            let mut new_name = format!("{new_stem}{ext}");
            if let Some(c) = case {
                new_name = casing::apply_case(&new_name, c, to);
            }
            let new_path = path.with_file_name(&new_name);
            let display = format!("{filename} -> {new_name}");
            renames.push((path.clone(), new_path, display));
        }
    }

    if renames.is_empty() {
        eprintln!("No files found with delimiter '{from}'.");
        return Ok(());
    }

    present_and_rename(&renames, dry_run, "delimiter conversions")
}

fn present_and_rename(
    renames: &[(PathBuf, PathBuf, String)],
    dry_run: bool,
    label: &str,
) -> Result<()> {
    if dry_run {
        println!("Proposed {label} (dry run):\n");
        for (_, _, display) in renames {
            println!("  {display}");
        }
        println!("\nNo files were renamed.");
        return Ok(());
    }

    let options: Vec<&str> = renames.iter().map(|(_, _, d)| d.as_str()).collect();
    let selected = inquire::MultiSelect::new("Select renames to apply:", options).prompt()?;
    let selected_set: std::collections::HashSet<&str> = selected.into_iter().collect();

    let mut renamed = 0u32;
    let mut skipped = 0u32;
    for (old_path, new_path, display) in renames {
        if !selected_set.contains(display.as_str()) {
            continue;
        }
        match std::fs::rename(old_path, new_path) {
            Ok(()) => {
                println!("  Renamed: {display}");
                renamed += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                println!("  Skipped: {display} (target already exists)");
                skipped += 1;
            }
            Err(e) => return Err(e.into()),
        }
    }

    println!("\nRenamed {renamed} file(s), skipped {skipped}.");
    Ok(())
}

fn collect_files(dir: &Path, recursive: bool) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        if ft.is_file() {
            files.push(entry.path());
        } else if ft.is_dir() && recursive {
            files.extend(collect_files(&entry.path(), true)?);
        }
    }
    Ok(files)
}
