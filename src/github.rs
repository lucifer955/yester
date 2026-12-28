//! GitHub integration.
//!
//! Works with a full `gh` login, a fine-grained token limited to a few repos,
//! an SSH key, or no `gh` at all:
//!
//! - **Push/pull** use SSH when an SSH key is set up for GitHub, otherwise
//!   HTTPS with whatever git credentials the user already has.
//! - **Creating the repo** uses `gh repo create` when allowed. Otherwise the
//!   user creates it on github.com (page pre-filled, private) and setup
//!   continues once git can reach it. The same happens when the token may
//!   create the repo but not open it.
//! - **The private check** asks GitHub anonymously, so it needs no token:
//!   a repo anyone can read without logging in is public and refused.

use crate::git::{run, run_with_env};
use crate::prompt;
use crate::spinner::Spinner;
use anyhow::{Result, bail};
use std::process::{Command, Stdio};
use std::time::Duration;

const TOKENS_PAGE: &str = "https://github.com/settings/personal-access-tokens";

pub struct Repo {
    pub full_name: String,
    pub url: String,
    pub created: bool,
}

/// Where GitHub lives. Overridable through environment variables for tests.
struct Endpoints {
    /// HTTPS base, e.g. `https://github.com` (`YESTER_GITHUB_URL`).
    https: String,
    /// SSH prefix, e.g. `git@github.com:` (`YESTER_GITHUB_SSH`).
    ssh: String,
}

impl Endpoints {
    fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        Endpoints {
            https: var("YESTER_GITHUB_URL")
                .unwrap_or_else(|| "https://github.com".to_string())
                .trim_end_matches('/')
                .to_string(),
            ssh: var("YESTER_GITHUB_SSH").unwrap_or_else(|| "git@github.com:".to_string()),
        }
    }

    fn https_url(&self, full_name: &str) -> String {
        format!("{}/{full_name}.git", self.https)
    }

    fn ssh_url(&self, full_name: &str) -> String {
        format!("{}{full_name}.git", self.ssh)
    }

    fn ssh_host(&self) -> &str {
        self.ssh.trim_end_matches(':')
    }
}

#[derive(Debug, PartialEq)]
enum Gh {
    Missing,
    LoggedOut,
    /// Logged in with a fine-grained token, which only works for chosen repos.
    LimitedToken,
    LoggedIn,
}

impl Gh {
    fn detect() -> Self {
        let Ok(status) = Command::new("gh").args(["auth", "status"]).output() else {
            return Gh::Missing;
        };
        if !status.status.success() {
            return Gh::LoggedOut;
        }
        // gh prints the kind of token here, with the secret part masked.
        let text = [status.stdout, status.stderr].concat();
        if String::from_utf8_lossy(&text).contains("github_pat_") {
            Gh::LimitedToken
        } else {
            Gh::LoggedIn
        }
    }

    fn is_logged_in(&self) -> bool {
        matches!(self, Gh::LimitedToken | Gh::LoggedIn)
    }
}

/// The GitHub username for the user's SSH key, if one is set up.
fn ssh_user(host: &str) -> Option<String> {
    let output = Command::new("ssh")
        .args([
            "-T",
            "-o",
            "BatchMode=yes",
            "-o",
            "ConnectTimeout=10",
            "-o",
            "StrictHostKeyChecking=accept-new",
            host,
        ])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    parse_ssh_greeting(&text)
}

/// Parse `Hi <user>! You've successfully authenticated, ...` from `ssh -T git@github.com`.
fn parse_ssh_greeting(text: &str) -> Option<String> {
    let rest = text.split("Hi ").nth(1)?;
    let (user, after) = rest.split_once('!')?;
    let valid = !user.is_empty() && !user.contains(char::is_whitespace);
    (valid && after.contains("successfully authenticated")).then(|| user.to_string())
}

/// Whether git can reach `url` with the user's own credentials, without prompting.
fn reachable(url: &str) -> bool {
    run_with_env("git", &["ls-remote", url], &[("GIT_TERMINAL_PROMPT", "0")]).is_ok()
}

/// Whether anyone can read the repo without logging in, i.e. it is public.
/// Private and missing repos both fail, because no credentials are offered.
fn publicly_readable(url: &str) -> bool {
    run_with_env(
        "git",
        &[
            "-c",
            "credential.helper=",
            "-c",
            "core.askPass=",
            "ls-remote",
            url,
        ],
        &[
            ("GIT_TERMINAL_PROMPT", "0"),
            ("GIT_ASKPASS", ""),
            ("SSH_ASKPASS", ""),
        ],
    )
    .is_ok()
}

fn new_repo_page(owner: &str, name: &str) -> String {
    format!(
        "https://github.com/new?owner={owner}&name={name}&visibility=private&description=yester+daily+notes"
    )
}

fn open_browser(url: &str) {
    let mut command = if cfg!(windows) {
        let mut c = Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(url);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    let _ = command.stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// Find the user's GitHub username.
fn find_owner(gh: &Gh, ssh_login: Option<&str>, can_prompt: bool) -> Result<String> {
    if gh.is_logged_in()
        && let Ok(login) = run("gh", &["api", "user", "--jq", ".login"])
        && !login.is_empty()
    {
        return Ok(login);
    }
    if let Some(login) = ssh_login {
        return Ok(login.to_string());
    }
    if can_prompt {
        let login = prompt::ask("Your GitHub username", "")?;
        if !login.is_empty() {
            return Ok(login);
        }
    }
    bail!("could not find your GitHub username. Use --github OWNER/NAME.")
}

/// Find or create the private repo `name` (or `owner/name`) and return a URL
/// git can push to, or `None` if the user skips GitHub for now. `can_prompt`
/// allows questions and opening the browser.
pub fn connect(name: &str, can_prompt: bool) -> Result<Option<Repo>> {
    let endpoints = Endpoints::from_env();
    println!();
    let spinner = Spinner::start("Checking your GitHub login");
    let mut gh = Gh::detect();
    let ssh_login = ssh_user(endpoints.ssh_host());
    drop(spinner);

    if gh == Gh::LoggedOut && ssh_login.is_none() && can_prompt {
        println!("You are not logged in to GitHub yet. Starting `gh auth login`.\n");
        let _ = Command::new("gh").args(["auth", "login"]).status();
        gh = Gh::detect();
    }
    println!("{}\n", describe_login(&gh, ssh_login.is_some()));

    let (owner, repo_name) = match name.split_once('/') {
        Some((owner, repo)) => (owner.to_string(), repo.to_string()),
        None => (
            find_owner(&gh, ssh_login.as_deref(), can_prompt)?,
            name.to_string(),
        ),
    };
    let full_name = format!("{owner}/{repo_name}");

    let url = if ssh_login.is_some() {
        endpoints.ssh_url(&full_name)
    } else {
        if gh.is_logged_in() {
            // Let git use the gh login for HTTPS; harmless if it lacks access.
            let _ = run("gh", &["auth", "setup-git"]);
        }
        endpoints.https_url(&full_name)
    };

    let mut created = false;
    let spinner = Spinner::start("Looking for the repo");
    let exists = reachable(&url);
    drop(spinner);
    if !exists {
        let spinner = Spinner::start("Creating the repo");
        let todo = match create(&gh, &full_name) {
            Ok(()) => {
                created = true;
                (!reachable_soon(&url)).then_some(Step::GiveAccess)
            }
            Err(reason) if reason.contains("already exists") => Some(Step::GiveAccess),
            Err(reason) => Some(Step::Create(reason)),
        };
        drop(spinner);
        if let Some(step) = todo {
            let help = step.explain(&owner, &repo_name, &gh, ssh_login.is_some());
            if !can_prompt {
                bail!("{help}\nThen run the same command again.");
            }
            println!("{help}\n");
            open_browser(&step.page(&owner, &repo_name));
            if !wait_until_reachable(&url)? {
                return Ok(None);
            }
        }
    }

    if publicly_readable(&endpoints.https_url(&full_name)) {
        bail!(
            "{full_name} is a public repo, so anyone could read your notes. \
             Choose another name, or make it private first \
             (GitHub: Settings → General → Danger Zone → Change visibility)."
        );
    }

    Ok(Some(Repo {
        full_name,
        url,
        created,
    }))
}

/// Say up front what this login means for saving notes on GitHub.
fn describe_login(gh: &Gh, has_ssh: bool) -> &'static str {
    match gh {
        _ if has_ssh => "You have an SSH key on GitHub. yester will use it to save your notes.",
        Gh::LoggedIn => "You are logged in with GitHub CLI. yester can do the rest.",
        Gh::LimitedToken => {
            "You are logged in with a fine-grained token, which only works for the repos you chose.\n\
             To save notes on GitHub, the token needs access to your notes repo too."
        }
        Gh::Missing | Gh::LoggedOut => {
            "No GitHub login found on this computer. To save notes on GitHub, you need one:\n  \
             - Easiest: install GitHub CLI (https://cli.github.com) and run `gh auth login`\n  \
             - Or add an SSH key: https://github.com/settings/keys"
        }
    }
}

/// Create the private repo with `gh`, or say why that isn't possible.
fn create(gh: &Gh, full_name: &str) -> Result<(), String> {
    if !gh.is_logged_in() {
        return Err("gh is not installed or not logged in".to_string());
    }
    let about = ["--private", "--description", "yester daily notes"];
    let args = [&["repo", "create", full_name], &about[..]].concat();
    run("gh", &args).map(drop).map_err(|err| {
        let err = err.to_string();
        err.rsplit("failed: ")
            .next()
            .unwrap_or(&err)
            .trim()
            .to_string()
    })
}

/// A new repo can take a moment before Git finds it.
fn reachable_soon(url: &str) -> bool {
    (0..3).any(|attempt| {
        std::thread::sleep(Duration::from_secs(attempt));
        reachable(url)
    })
}

/// Something only the user can do, on github.com.
enum Step {
    /// Create the repo. yester could not, for this reason.
    Create(String),
    /// The repo exists, but the login may not open it. Fine-grained tokens can
    /// create a repo without getting access to it.
    GiveAccess,
}

impl Step {
    /// The page to open in the browser.
    fn page(&self, owner: &str, name: &str) -> String {
        match self {
            Step::Create(_) => new_repo_page(owner, name),
            Step::GiveAccess => TOKENS_PAGE.to_string(),
        }
    }

    fn explain(&self, owner: &str, name: &str, gh: &Gh, has_ssh: bool) -> String {
        let mut steps = Vec::new();
        let title = match self {
            Step::Create(reason) => {
                steps.push(format!(
                    "Create the repo. The form is filled in, keep it Private:\n     {}",
                    self.page(owner, name)
                ));
                format!("yester could not create {owner}/{name} for you ({reason}).")
            }
            Step::GiveAccess => {
                format!("{owner}/{name} exists on GitHub, but your login can't open it yet.")
            }
        };
        if !has_ssh && *gh == Gh::LimitedToken {
            steps.push(format!("Open {TOKENS_PAGE} and edit your token."));
            steps.push(format!("Under \"Repository access\", add {name}."));
            steps.push(
                "Under \"Permissions\", set Contents to \"Read and write\". Save.".to_string(),
            );
        } else if !has_ssh || matches!(self, Step::GiveAccess) {
            steps.push(format!(
                "Log in with an account that can write to {owner}/{name}: run `gh auth login`\n     \
                 in another terminal, or add an SSH key at https://github.com/settings/keys"
            ));
        }

        let steps: Vec<String> = (1..)
            .zip(steps)
            .map(|(number, step)| format!("  {number}. {step}"))
            .collect();
        format!(
            "{title}\nTo save your notes there, do this once:\n\n{}",
            steps.join("\n")
        )
    }
}

/// Let the user take the steps. Returns false if they skip GitHub for now.
fn wait_until_reachable(url: &str) -> Result<bool> {
    loop {
        let answer = prompt::ask(
            "Press Enter when you are done, or type \"skip\" to keep notes on this computer for now",
            "",
        )?;
        if answer.eq_ignore_ascii_case("skip") {
            return Ok(false);
        }
        let spinner = Spinner::start("Checking");
        let is_ready = reachable(url);
        drop(spinner);
        if is_ready {
            return Ok(true);
        }
        println!("Not yet: Git still can't open {url}\nCheck the steps above and try again.\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ssh_greeting() {
        let ok = "Hi lucifer955! You've successfully authenticated, but GitHub does not provide shell access.";
        assert_eq!(parse_ssh_greeting(ok).as_deref(), Some("lucifer955"));
        assert_eq!(
            parse_ssh_greeting("git@github.com: Permission denied (publickey)."),
            None
        );
        assert_eq!(parse_ssh_greeting("Hi there! Welcome"), None);
    }

    #[test]
    fn steps_match_the_login() {
        let explain = |step: Step, gh, ssh| step.explain("me", "notes", &gh, ssh);

        let help = explain(Step::GiveAccess, Gh::LimitedToken, false);
        assert!(
            help.contains("1. Open https://github.com/settings/personal"),
            "{help}"
        );
        assert!(
            help.contains("add notes") && help.contains("3. Under"),
            "{help}"
        );

        let help = explain(Step::Create("no".to_string()), Gh::LimitedToken, false);
        assert!(
            help.contains("1. Create the repo") && help.contains("4. Under"),
            "{help}"
        );

        // With an SSH key, creating the repo is all there is to do.
        let help = explain(Step::Create("no".to_string()), Gh::Missing, true);
        assert!(!help.contains("  2."), "{help}");

        let help = explain(Step::Create("no".to_string()), Gh::Missing, false);
        assert!(
            help.contains("2. Log in") && !help.contains("token"),
            "{help}"
        );
    }

    #[test]
    fn builds_urls() {
        let endpoints = Endpoints {
            https: "https://github.com".to_string(),
            ssh: "git@github.com:".to_string(),
        };
        assert_eq!(
            endpoints.https_url("me/notes"),
            "https://github.com/me/notes.git"
        );
        assert_eq!(endpoints.ssh_url("me/notes"), "git@github.com:me/notes.git");
        assert_eq!(endpoints.ssh_host(), "git@github.com");
        assert_eq!(
            new_repo_page("me", "notes"),
            "https://github.com/new?owner=me&name=notes&visibility=private&description=yester+daily+notes"
        );
    }

    #[test]
    fn missing_repo_is_not_public() {
        let temp = tempfile::TempDir::new().unwrap();
        let url = format!("file://{}/nope.git", temp.path().display());
        assert!(!publicly_readable(&url));
        assert!(!reachable(&url));
    }
}
