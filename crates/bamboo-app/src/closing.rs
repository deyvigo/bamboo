//! Whether a tab or a window closes: right away while its shells wait at the prompt, and
//! after asking while a program runs in the foreground (H8.2, H9.4).

use bamboo_pty::ForegroundProcess;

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

/// What closing the window does (H12.5): Bamboo stays in the Dock without one, as
/// other macOS applications, unless `quit-after-last-window-closed` says to end it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterClose {
    StayInDock,
    Quit,
}

pub fn after_close(quit_after_last_window_closed: bool) -> AfterClose {
    if quit_after_last_window_closed {
        AfterClose::Quit
    } else {
        AfterClose::StayInDock
    }
}

/// Whether to close a window whose tabs have `running` in their foreground, one per tab
/// where a program other than the shell runs. `confirm` asks the user with what the
/// question says, and is only called when one runs.
pub fn should_close_all(running: &[ForegroundProcess], confirm: impl FnOnce(&str) -> bool) -> bool {
    if running.is_empty() {
        return true;
    }
    let names: Vec<Option<&str>> = running
        .iter()
        .map(|process| process.name.as_deref())
        .collect();
    confirm(&all_running_detail(&names))
}

/// What the question says about the programs that run in the tabs of a window: the
/// first one with a known name, and how many more.
pub fn all_running_detail(names: &[Option<&str>]) -> String {
    let count = names.len();
    if count <= 1 {
        return running_detail(names.first().copied().flatten());
    }
    let more = count - 1;
    let programs = if more == 1 { "program" } else { "programs" };
    match names.iter().copied().flatten().next() {
        Some(name) => {
            format!(
                "“{name}” and {more} more {programs} are still running in it and will be ended."
            )
        }
        None => format!("{count} programs are still running in it and will be ended."),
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

    #[test]
    fn a_window_whose_shells_wait_closes_without_asking() {
        assert!(should_close_all(&[], |_| panic!("it must not ask")));
    }

    #[test]
    fn a_window_with_programs_asks_and_the_answer_decides() {
        let programs = [
            ForegroundProcess {
                pid: 1,
                name: Some("vim".into()),
            },
            ForegroundProcess {
                pid: 2,
                name: Some("cargo".into()),
            },
        ];
        let mut asked = String::new();
        assert!(should_close_all(&programs, |detail| {
            asked = detail.to_string();
            true
        }));
        assert_eq!(
            asked,
            "“vim” and 1 more program are still running in it and will be ended."
        );
        assert!(!should_close_all(&programs, |_| false));
    }

    #[test]
    fn the_question_for_a_window_counts_the_programs() {
        assert_eq!(
            all_running_detail(&[Some("vim")]),
            "“vim” is still running in it and will be ended."
        );
        assert_eq!(
            all_running_detail(&[None, Some("top"), None]),
            "“top” and 2 more programs are still running in it and will be ended."
        );
        assert_eq!(
            all_running_detail(&[None, None]),
            "2 programs are still running in it and will be ended."
        );
        assert_eq!(
            all_running_detail(&[None]),
            "A program is still running in it and will be ended."
        );
    }

    #[test]
    fn closing_the_window_keeps_bamboo_in_the_dock_unless_asked() {
        assert_eq!(after_close(false), AfterClose::StayInDock);
        assert_eq!(after_close(true), AfterClose::Quit);
    }
}
