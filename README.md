# Burnish

An LLM-assisted file renaming tool. Burnish scans a folder for files with messy, concatenated names and uses an LLM to intelligently split them into clean, human-readable filenames.

```
pythonfordummies.pdf  -->  python-for-dummies.pdf
introductiontoalgorithms.epub  -->  introduction-to-algorithms.epub
visualizinggenerativeai_howaipaintswritesandassists.pdf  -->  visualizing-generative-ai-how-ai-paints-writes-and-assists.pdf
```

## Getting Started

### Installation

```bash
cargo install --path .
```

### Configuration

Run the interactive setup to configure your LLM backend and API key:

```bash
burnish --init
```

The setup wizard will:
1. Ask you to choose an LLM backend (Anthropic or OpenAI)
2. Prompt for your API key
3. For OpenAI, optionally set a custom base URL (for Ollama, LM Studio, etc.)
4. Fetch available models from the API and let you pick from the list
5. Set your preferred word delimiter

This creates a config file at `~/.config/burnish/config.toml` (owner-readable only) with the following options:

```toml
delimiter = "-"        # Word delimiter for renamed files
api = "anthropic"      # LLM backend: "anthropic" or "openai"
model = "claude-sonnet-4-20250514"  # Model name
api_key = "sk-..."     # Your API key
api_url = "https://api.openai.com"  # Optional: base URL (for Ollama, LM Studio, etc.)
batch_size = 20        # Number of filenames per LLM request
```

API keys can also be set via environment variables (`ANTHROPIC_API_KEY` or `OPENAI_API_KEY`).

## Usage

### AI-Powered Renaming

Scan a folder and get LLM-suggested renames:

```bash
burnish /path/to/folder
```

Burnish identifies candidate files — those with long, unseparated names — sends them to your configured LLM, and presents the suggestions interactively for you to accept or reject.

Preview suggestions without renaming:

```bash
burnish /path/to/folder --dry-run
```

Scan subdirectories too:

```bash
burnish /path/to/folder --recursive
```

### Delimiter Conversion

Convert delimiters without AI. No API key needed:

```bash
# Convert underscores to hyphens (default)
burnish /path/to/folder --convert-delimiters

# Convert spaces to hyphens
burnish /path/to/folder --convert-delimiters --from-delimiter " "

# Convert underscores to dots
burnish /path/to/folder --convert-delimiters --from-delimiter "_" --delimiter "."
```

### Case Conversion

Change filename casing without AI:

```bash
# Title case (capitalize each word)
burnish /path/to/folder --convert-case --case title
# working-with-python.pdf  -->  Working-With-Python.pdf

# Uppercase
burnish /path/to/folder --convert-case --case upper

# Lowercase
burnish /path/to/folder --convert-case --case lower
```

### Combining Options

Case conversion can be combined with other modes:

```bash
# AI rename + title case
burnish /path/to/folder --case title
# pythonfordummies.pdf  -->  Python-For-Dummies.pdf

# Delimiter conversion + title case
burnish /path/to/folder --convert-delimiters --case title
# working_with_python.pdf  -->  Working-With-Python.pdf

# Delimiter conversion + title case + custom delimiter
burnish /path/to/folder --convert-delimiters --from-delimiter "_" --delimiter " " --case title
# working_with_python.pdf  -->  Working With Python.pdf
```

## Flags Reference

| Flag | Description |
|------|-------------|
| `<PATH>` | Folder to scan for files to rename |
| `--init` | Interactively set up the config file |
| `--convert-delimiters` | Convert delimiters in filenames (no AI) |
| `--convert-case` | Convert filename casing (no AI, requires `--case`) |
| `--from-delimiter <STR>` | Source delimiter to replace (default: `_`, requires `--convert-delimiters`) |
| `--delimiter <STR>` | Target word delimiter (overrides config) |
| `--case <CASE>` | Case style: `lower`, `title`, or `upper` |
| `--api <API>` | LLM backend: `anthropic` or `open-ai` |
| `--model <MODEL>` | Model name (overrides config) |
| `--api-url <URL>` | Base URL for API (for Ollama, LM Studio, etc.) |
| `--batch-size <N>` | Number of filenames per LLM request |
| `--dry-run` | Show suggestions without renaming |
| `-r`, `--recursive` | Scan subdirectories recursively |

## How Candidate Detection Works

Burnish identifies files that likely need renaming using these rules:

- **Minimum length**: Filename stem must be at least 8 characters
- **Not all-uppercase**: Skips names like `README` or `LICENSE`
- **No delimiters**: Files with no spaces, hyphens, underscores, or dots in the stem are always candidates
- **Under-delimited**: Files with delimiters are still candidates if the average segment length exceeds 12 characters (e.g. `visualizinggenerativeai_howaipaintswritesandassists.pdf`)

## Supported LLM Backends

- **Anthropic** — Claude models via the Messages API
- **OpenAI-compatible** — OpenAI, Ollama, LM Studio, or any service that implements the chat completions API. Set `api_url` in config to point to your local or custom endpoint.