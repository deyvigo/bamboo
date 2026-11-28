//! The injection run by the zsh of the system, in a temporary `HOME`: each case compares
//! what zsh loads and leaves behind with and without Bamboo.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

use bamboo_shell::{RESOURCES, install, zsh_env};

const ZSH: &str = "/bin/zsh";
const STARTUP: [&str; 4] = [".zshenv", ".zprofile", ".zshrc", ".zlogin"];

/// Prints the variables the injection touches, telling unset from empty.
const REPORT: &str = r#"print -r -- "ZDOTDIR=${ZDOTDIR-<unset>} ORIGINAL=${BAMBOO_ZSH_ZDOTDIR-<unset>} INTEGRATION=${BAMBOO_SHELL_INTEGRATION-<unset>}""#;

fn has_zsh() -> bool {
    let found = Path::new(ZSH).exists();
    if !found {
        eprintln!("skipped: {ZSH} not found");
    }
    found
}

/// A temporary `HOME`, a second folder of startup files and Bamboo's resources.
struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir()
            .join(format!("bamboo-zsh-{name}-{}", std::process::id()))
            .canonicalize_or_self();
        let _ = fs::remove_dir_all(&root);
        for folder in ["home", "zdot"] {
            fs::create_dir_all(root.join(folder)).unwrap();
            for file in STARTUP {
                let line = format!("print -r -- {folder}/{file} >> \"$LOG\"\n");
                fs::write(root.join(folder).join(file), line).unwrap();
            }
        }
        Self { root }
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn zdot(&self) -> PathBuf {
        self.root.join("zdot")
    }

    fn log(&self) -> PathBuf {
        self.root.join("log")
    }

    fn resources(&self) -> PathBuf {
        self.root.join("resources")
    }

    /// Adds `text` at the top of a startup file of `HOME`.
    fn prepend(&self, file: &str, text: &str) {
        let path = self.home().join(file);
        let old = fs::read_to_string(&path).unwrap();
        fs::write(&path, format!("{text}\n{old}")).unwrap();
    }

    /// Runs zsh with `args` and the user's `ZDOTDIR`, injected or not. Returns the files
    /// it loaded, in order, and what it wrote.
    fn run(&self, injected: bool, zdotdir: Option<&str>, args: &[&str]) -> Run {
        self.run_with_input(injected, zdotdir, args, "")
    }

    /// [`Sandbox::run`] with `input` as what is typed: with `-i` and no `-c`, zsh runs
    /// its lines and its `precmd` hooks as at a prompt.
    fn run_with_input(
        &self,
        injected: bool,
        zdotdir: Option<&str>,
        args: &[&str],
        input: &str,
    ) -> Run {
        let _ = fs::remove_file(self.log());
        let mut command = Command::new(ZSH);
        command
            .args(args)
            .current_dir(&self.root)
            .env_clear()
            .env("HOME", self.home())
            .env("LOG", self.log())
            .env("PATH", "/usr/bin:/bin")
            // As Bamboo gives it to every session, injected or not.
            .env(RESOURCES, self.resources());
        if let Some(value) = zdotdir {
            command.env("ZDOTDIR", value);
        }
        let dir = install(&self.resources()).unwrap();
        if injected {
            let injection = zsh_env(zdotdir.map(OsString::from), &dir);
            for name in &injection.remove {
                command.env_remove(name);
            }
            command.envs(injection.set);
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        Run {
            loaded: fs::read_to_string(self.log()).unwrap_or_default(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

trait CanonicalizeOrSelf {
    fn canonicalize_or_self(self) -> PathBuf;
}

impl CanonicalizeOrSelf for PathBuf {
    /// `/var` is a link to `/private/var` on macOS; zsh shows the real path.
    fn canonicalize_or_self(self) -> PathBuf {
        let parent = self.parent().unwrap().canonicalize().unwrap();
        parent.join(self.file_name().unwrap())
    }
}

#[derive(Debug, PartialEq)]
struct Run {
    loaded: String,
    stdout: String,
    stderr: String,
}

/// `stdout` of an injected run, with the integration marked as loaded or not.
fn with_integration(baseline: &str, loaded: bool) -> String {
    let value = if loaded { "1" } else { "<unset>" };
    baseline.replace("INTEGRATION=<unset>", &format!("INTEGRATION={value}"))
}

/// The ways of starting zsh and whether each is interactive.
const MODES: [(&[&str], bool); 4] = [
    (&["-l", "-i", "-c", REPORT], true),
    (&["-i", "-c", REPORT], true),
    (&["-l", "-c", REPORT], false),
    (&["-c", REPORT], false),
];

#[test]
fn the_user_files_load_once_and_zdotdir_comes_back() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("once");
    let zdot = sandbox.zdot();
    for zdotdir in [None, Some(""), Some(zdot.to_str().unwrap())] {
        for (args, interactive) in MODES {
            let plain = sandbox.run(false, zdotdir, args);
            let injected = sandbox.run(true, zdotdir, args);
            let case = format!("ZDOTDIR={zdotdir:?} args={:?}", &args[..args.len() - 1]);
            assert!(
                plain.stdout.contains("ORIGINAL=<unset>"),
                "{case}: {plain:?}"
            );
            assert!(!plain.loaded.is_empty() || zdotdir == Some(""), "{case}");
            assert_eq!(injected.loaded, plain.loaded, "{case}");
            assert_eq!(
                injected.stdout,
                with_integration(&plain.stdout, interactive),
                "{case}"
            );
            assert_eq!(injected.stderr, plain.stderr, "{case}");
        }
    }
}

#[test]
fn every_startup_file_is_read_in_order() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("order");
    let injected = sandbox.run(true, None, &["-l", "-i", "-c", REPORT]);
    let expected: String = STARTUP
        .iter()
        .map(|file| format!("home/{file}\n"))
        .collect();
    assert_eq!(injected.loaded, expected);
}

#[test]
fn a_zshenv_that_moves_zdotdir_is_followed() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("moves");
    let zdot = sandbox.zdot();
    sandbox.prepend(".zshenv", &format!("ZDOTDIR={}", zdot.display()));
    for (args, _) in MODES {
        let plain = sandbox.run(false, None, args);
        let injected = sandbox.run(true, None, args);
        assert!(plain.loaded.starts_with("home/.zshenv\n"), "{plain:?}");
        assert_eq!(injected.loaded, plain.loaded, "{args:?}");
    }
    let injected = sandbox.run(true, None, &["-l", "-i", "-c", REPORT]);
    assert!(injected.loaded.ends_with("zdot/.zshrc\nzdot/.zlogin\n"));
}

#[test]
fn a_zshenv_that_returns_early_still_loads_the_integration() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("returns");
    let path = sandbox.home().join(".zshenv");
    let old = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        format!("{old}return 1\nprint -r -- never >> \"$LOG\"\n"),
    )
    .unwrap();
    for (args, interactive) in MODES {
        let plain = sandbox.run(false, None, args);
        let injected = sandbox.run(true, None, args);
        assert!(!plain.loaded.contains("never"), "{plain:?}");
        assert_eq!(injected.loaded, plain.loaded, "{args:?}");
        assert_eq!(
            injected.stdout,
            with_integration(&plain.stdout, interactive),
            "{args:?}"
        );
    }
}

#[test]
fn a_broken_zshenv_stops_the_startup_as_without_bamboo() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("broken");
    let path = sandbox.home().join(".zshenv");
    let old = fs::read_to_string(&path).unwrap();
    // An error zsh does not recover from: the rest of the startup is skipped.
    fs::write(
        &path,
        format!("{old}: ${{nope?broken}}\nprint -r -- never >> \"$LOG\"\n"),
    )
    .unwrap();
    for (args, _) in MODES {
        let plain = sandbox.run(false, None, args);
        let injected = sandbox.run(true, None, args);
        assert_eq!(plain.loaded, "home/.zshenv\n", "{plain:?}");
        assert_eq!(injected, plain, "{args:?}");
    }
}

#[test]
fn the_shell_is_left_as_without_bamboo() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("same");
    sandbox.prepend(
        ".zshenv",
        "setopt extended_glob\nuser_var=kept\nuser_fn() { :; }",
    );
    // Every parameter, option and function; `_` changes on each command. What Bamboo
    // adds in interactive shells is left out: its marker, its functions and its hook.
    let dump = r#"print -rl -- ${(ok)parameters:#(_|BAMBOO_SHELL_INTEGRATION|precmd_functions|preexec_functions)} ; print -rl -- hooks ${precmd_functions:#_bamboo_precmd} ${preexec_functions:#_bamboo_preexec} ; print -rl -- ${(ok)functions:#_bamboo_*} ; setopt ; env | sort"#;
    for (args, _) in MODES {
        let mut args = args.to_vec();
        *args.last_mut().unwrap() = dump;
        let plain = sandbox.run(false, None, &args);
        let injected = sandbox.run(true, None, &args);
        assert!(plain.stdout.contains("user_var\n"), "{plain:?}");
        assert!(plain.stdout.contains("user_fn\n"), "{plain:?}");
        assert!(plain.stdout.contains("extendedglob\n"), "{plain:?}");
        assert_eq!(injected, plain, "{args:?}");
    }
}

#[test]
fn aliases_and_functions_of_the_user_do_not_break_it() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("aliases");
    let dir = install(&sandbox.root.join("resources")).unwrap();
    // What a /etc/zshenv could define before Bamboo's .zshenv runs.
    let hostile = sandbox.root.join("hostile.zsh");
    fs::write(
        &hostile,
        "alias builtin=false source=false unset=false export=false typeset=false return=false\n\
         unset() { false }\nexport() { false }\nsource() { false }\ntypeset() { false }\n",
    )
    .unwrap();
    let script = format!(
        "builtin source {hostile:?}\nBAMBOO_ZSH_ZDOTDIR=/elsewhere\nZDOTDIR=/injected\n\
         'builtin' 'source' {:?}\n{REPORT}\n",
        dir.join(".zshenv"),
    );
    let output = Command::new(ZSH)
        .args(["-f", "-i", "-c", &script])
        .env_clear()
        .env("HOME", sandbox.home())
        .env("LOG", sandbox.log())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        stdout,
        "ZDOTDIR=/elsewhere ORIGINAL=<unset> INTEGRATION=1\n",
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn the_hooks_load_once() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("twice");
    let dir = install(&sandbox.root.join("resources")).unwrap();
    let file = dir.join("bamboo.zsh");
    let script = format!(
        "source {file:?}\nBAMBOO_SHELL_INTEGRATION=first\nsource {file:?}\n\
         print -r -- $BAMBOO_SHELL_INTEGRATION ${{(t)BAMBOO_SHELL_INTEGRATION}}\n\
         unset BAMBOO_SHELL_INTEGRATION\nsource {file:?}\n\
         _bamboo_precmd > /dev/null\n_bamboo_precmd > /dev/null\n\
         print -r -- $precmd_functions / $chpwd_functions"
    );
    let output = Command::new(ZSH)
        .args(["-f", "-c", &script])
        .output()
        .unwrap();
    // Set once, and not exported; each hook once even when loaded again.
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "first scalar\n_bamboo_precmd / _bamboo_report_pwd\n"
    );
}

#[test]
fn a_child_zsh_is_not_injected() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("child");
    let child = format!(
        "print -r -- --- >> \"$LOG\"; {ZSH} -i -c {}",
        shell_quote(REPORT)
    );
    let injected = sandbox.run(true, None, &["-i", "-c", &child]);
    assert_eq!(
        injected.loaded,
        "home/.zshenv\nhome/.zshrc\n---\nhome/.zshenv\nhome/.zshrc\n"
    );
    assert_eq!(
        injected.stdout,
        "ZDOTDIR=<unset> ORIGINAL=<unset> INTEGRATION=<unset>\n"
    );
}

fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// Every file under `dir` with its content and time of change.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(snapshot(&path));
        } else {
            let modified = fs::metadata(&path).unwrap().modified().unwrap();
            files.insert(path.clone(), (fs::read(&path).unwrap(), modified));
        }
    }
    files
}

#[test]
fn no_file_of_the_user_changes() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("untouched");
    let zdot = sandbox.zdot();
    let home_before = snapshot(&sandbox.home());
    let zdot_before = snapshot(&zdot);
    for zdotdir in [None, Some(zdot.to_str().unwrap())] {
        for (args, _) in MODES {
            sandbox.run(true, zdotdir, args);
        }
    }
    assert_eq!(snapshot(&sandbox.home()), home_before);
    assert_eq!(snapshot(&zdot), zdot_before);
}

/// The paths of the `OSC 7` in `output`, decoded, in order.
fn reported_directories(output: &str) -> Vec<String> {
    output
        .split("\x1b]7;file://")
        .skip(1)
        .map(|rest| {
            let url = &rest[..rest.find("\x1b\\").expect("OSC 7 ends with ST")];
            let path = &url[url.find('/').expect("a path after the host")..];
            assert!(
                path.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"/._~-%".contains(&b)),
                "{path}"
            );
            let mut bytes = Vec::new();
            let mut rest = path.as_bytes();
            while let Some((&byte, tail)) = rest.split_first() {
                if byte == b'%' {
                    let hex = std::str::from_utf8(&tail[..2]).unwrap();
                    bytes.push(u8::from_str_radix(hex, 16).unwrap());
                    rest = &tail[2..];
                } else {
                    bytes.push(byte);
                    rest = tail;
                }
            }
            String::from_utf8(bytes).unwrap()
        })
        .collect()
}

#[test]
fn the_directory_is_reported_at_each_prompt_and_change() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("osc7");
    let odd = sandbox.root.join("a b;c%d/ñandú");
    fs::create_dir_all(&odd).unwrap();
    let start = sandbox.root.to_str().unwrap().to_owned();
    let odd = odd.to_str().unwrap().to_owned();
    // A `cd` inside a command, then the next prompt.
    let input = format!(
        "cd {} && print -r -- inside\nprint -r -- after\n",
        shell_quote(&odd)
    );
    let injected = sandbox.run_with_input(true, None, &["-i"], &input);
    assert_eq!(
        reported_directories(&injected.stdout),
        [start.as_str(), &odd, &odd, &odd],
        "{injected:?}"
    );
    // The change is told before the command goes on.
    let change = injected.stdout.find("inside").unwrap();
    assert_eq!(
        reported_directories(&injected.stdout[..change]),
        [start.as_str(), &odd]
    );

    let plain = sandbox.run_with_input(false, None, &["-i"], &input);
    assert!(!plain.stdout.contains("\x1b]7;"), "{plain:?}");
}

#[test]
fn nothing_is_reported_while_the_startup_files_run() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("quiet");
    sandbox.prepend(".zshrc", "cd /");
    for (args, _) in MODES {
        let injected = sandbox.run(true, None, args);
        assert!(
            !injected.stdout.contains("\x1b]7;"),
            "{args:?}: {injected:?}"
        );
    }
}

/// Runs the injected zsh in a terminal of its own (`script`), typing `input`, as zsh only
/// draws PROMPT_SP on a terminal. Returns all it wrote.
fn run_in_terminal(sandbox: &Sandbox, input: &str) -> String {
    let dir = install(&sandbox.root.join("resources")).unwrap();
    let injection = zsh_env(None, &dir);
    let mut command = Command::new("/usr/bin/script");
    command
        .args(["-q", "/dev/null", ZSH, "-i"])
        .current_dir(&sandbox.root)
        .env_clear()
        .env("HOME", sandbox.home())
        .env("LOG", sandbox.log())
        .env("PATH", "/usr/bin:/bin")
        .env("TERM", "xterm-256color")
        .envs(injection.set)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    // A pause before each line, so zsh reads it at a prompt as if typed.
    for line in input.lines() {
        std::thread::sleep(std::time::Duration::from_millis(300));
        stdin.write_all(format!("{line}\r").as_bytes()).unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn the_prompt_mark_comes_after_prompt_sp_and_the_output_mark_before_the_output() {
    if !has_zsh() || !Path::new("/usr/bin/script").exists() {
        eprintln!("skipped: no zsh or no script");
        return;
    }
    let sandbox = Sandbox::new("marks");
    sandbox.prepend(".zshrc", "PS1='MYPROMPT> '");
    // Output without a final line break, so zsh draws PROMPT_SP.
    let output = run_in_terminal(&sandbox, "printf OUT%s 2\nexit");
    let prompt_mark = "\x1b]133;A\x1b\\";
    let output_mark = "\x1b]133;C\x1b\\";
    let first_prompt = output.find("MYPROMPT> ").expect("a prompt");
    assert!(
        output[..first_prompt].contains(prompt_mark),
        "the first prompt has its mark: {output:?}"
    );
    let typed = output.find("printf OUT%s 2").expect("the command echoed");
    let mark = typed + output[typed..].find(output_mark).expect("C");
    let out = mark + output[mark..].find("OUT2").expect("the output after C");
    // PROMPT_SP: the `%` in reverse video, after the output and before the mark A.
    let percent = out + output[out..].find("%").expect("PROMPT_SP");
    let next_mark = percent + output[percent..].find(prompt_mark).expect("A");
    let next_prompt = next_mark + output[next_mark..].find("MYPROMPT> ").expect("prompt");
    assert!(out < percent && percent < next_mark && next_mark < next_prompt);
    // Between the mark and the prompt, zsh only goes back to the start of the row and
    // clears below: nothing that moves to another row.
    let between = &output[next_mark + prompt_mark.len()..next_prompt];
    assert!(!between.contains('\n'), "{between:?}");
}

/// The line a user puts in `.zshrc` to load the hooks by hand (H10.6).
const MANUAL: &str = r#"source "$BAMBOO_RESOURCES/shell-integration/zsh/bamboo.zsh""#;

/// Counts the marks of OSC 133 A and the OSC 7 in `output`.
fn marks(output: &str) -> (usize, usize) {
    (
        output.matches("\x1b]133;A\x1b\\").count(),
        output.matches("\x1b]7;").count(),
    )
}

#[test]
fn the_hooks_load_by_hand_without_the_injection() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("manual");
    // A `cd` after the line: nothing is told while the startup files run.
    sandbox.prepend(".zshrc", &format!("{MANUAL}\ncd /"));
    let input = format!("{REPORT}\nprint -r -- $precmd_functions / $preexec_functions\n");
    let manual = sandbox.run_with_input(false, None, &["-i"], &input);
    assert!(
        manual
            .stdout
            .contains("ZDOTDIR=<unset> ORIGINAL=<unset> INTEGRATION=1\n"),
        "{manual:?}"
    );
    assert!(
        manual.stdout.contains("_bamboo_precmd / _bamboo_preexec\n"),
        "{manual:?}"
    );
    // One prompt per line typed and the last one: each has its marks.
    assert_eq!(marks(&manual.stdout), (3, 3), "{manual:?}");
    let first = manual.stdout.find("\x1b]133;A").unwrap();
    assert!(!manual.stdout[..first].contains("\x1b]7;"), "{manual:?}");
    assert_eq!(reported_directories(&manual.stdout)[0], "/");

    // The same as injected, without the line.
    let plain = Sandbox::new("manual-plain");
    plain.prepend(".zshrc", "cd /");
    let injected = plain.run_with_input(true, None, &["-i"], &input);
    assert_eq!(manual.stdout, injected.stdout);
}

#[test]
fn loading_by_hand_an_injected_shell_changes_nothing() {
    if !has_zsh() {
        return;
    }
    let input = "print -r -- $precmd_functions / $preexec_functions / $chpwd_functions\ncd /\n";
    let sandbox = Sandbox::new("manual-injected");
    let injected = sandbox.run_with_input(true, None, &["-i"], input);
    sandbox.prepend(".zshrc", MANUAL);
    let both = sandbox.run_with_input(true, None, &["-i"], input);
    assert!(
        both.stdout
            .contains("_bamboo_precmd / _bamboo_preexec / _bamboo_report_pwd\n"),
        "{both:?}"
    );
    assert_eq!(both, injected);
}

#[test]
fn a_child_zsh_loads_the_hooks_by_hand() {
    if !has_zsh() {
        return;
    }
    let sandbox = Sandbox::new("manual-child");
    sandbox.prepend(".zshrc", MANUAL);
    let child = format!("{ZSH} -i -c {}", shell_quote(REPORT));
    for injected in [false, true] {
        let run = sandbox.run(injected, None, &["-i", "-c", &child]);
        assert_eq!(
            run.stdout, "ZDOTDIR=<unset> ORIGINAL=<unset> INTEGRATION=1\n",
            "{injected}: {run:?}"
        );
    }
}
