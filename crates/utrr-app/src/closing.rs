//! Whether a tab closes: right away while its shell waits at the prompt, and after asking
//! while a program runs in the foreground (H8.2).

use utrr_pty::ForegroundProcess;

/// Whether to close a tab whose foreground is `foreground`. `confirm` asks the user,
/// with the name of the program if it is known, and is only called when one runs.
pub fn should_close(
    foreground: Option<ForegroundProcess>,
    confirm: impl FnOnce(Option<&str>) -> bool,
) -> bool {
    match foreground {
        None => true,
        Some(process) => confirm(process.name.as_deref()),
    }
}

/// What the question says about the program that runs.
pub fn running_detail(program: Option<&str>) -> String {
    match program {
        Some(name) => format!("“{name}” is still running in it and will be ended."),
        None => "A program is still running in it and will be ended.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running(name: Option<&str>) -> Option<ForegroundProcess> {
        Some(ForegroundProcess {
            pid: 42,
            name: name.map(str::to_string),
        })
    }

    #[test]
    fn a_shell_at_its_prompt_closes_without_asking() {
        assert!(should_close(None, |_| panic!("it must not ask")));
    }

    #[test]
    fn a_running_program_asks_with_its_name_and_the_answer_decides() {
        let mut asked = None;
        assert!(should_close(running(Some("vim")), |name| {
            asked = name.map(str::to_string);
            true
        }));
        assert_eq!(asked.as_deref(), Some("vim"));
        assert!(!should_close(running(Some("vim")), |_| false));
    }

    #[test]
    fn the_question_names_the_program_when_it_is_known() {
        assert_eq!(
            running_detail(Some("cargo")),
            "“cargo” is still running in it and will be ended."
        );
        assert_eq!(
            running_detail(None),
            "A program is still running in it and will be ended."
        );
    }
}
