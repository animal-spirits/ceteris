//! Command registry (ADR 0188): every action is a named command, and keys, buttons and menus
//! reach it through the registry. The shell carries the Time and Map groups of the standard
//! keymap; the palette, vim mode and the rest arrive with P3, whose registry this becomes.

use ceteris_run::EditKind;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    TogglePause,
    Run,
    Pause,
    Speed(u8),
    Faster,
    Slower,
    Step,
    /// Pan by a fraction of the viewport, right and down.
    Pan(i8, i8),
    ZoomIn,
    ZoomOut,
    ZoomReset,
    /// Show or hide the branch manager.
    ToggleBranches,
    /// Open the pedia at the hovered term, or close it (ADR 0158).
    TogglePedia,
    /// Scenario files (ADR 0211): the scenario file is the save.
    FileNew,
    FileOpen,
    FileSave,
    FileSaveAs,
    /// Write a scenario from another build as a new file pinned to this one (ADR 0440).
    FileResimulate,
}

impl Command {
    /// File commands open dialogs, so the window runs them outside its state borrow.
    pub fn is_file(self) -> bool {
        matches!(
            self,
            Self::FileNew
                | Self::FileOpen
                | Self::FileSave
                | Self::FileSaveAs
                | Self::FileResimulate
        )
    }

    pub fn name(self) -> String {
        match self {
            Self::TogglePause => "time.toggle-pause".into(),
            Self::Run => "time.run".into(),
            Self::Pause => "time.pause".into(),
            Self::Speed(s) => format!("time.speed {s}"),
            Self::Faster => "time.faster".into(),
            Self::Slower => "time.slower".into(),
            Self::Step => "time.step".into(),
            Self::Pan(x, y) => format!("map.pan {x} {y}"),
            Self::ZoomIn => "map.zoom-in".into(),
            Self::ZoomOut => "map.zoom-out".into(),
            Self::ZoomReset => "map.zoom-reset".into(),
            Self::ToggleBranches => "view.branches".into(),
            Self::TogglePedia => "view.pedia".into(),
            Self::FileNew => "file.new".into(),
            Self::FileOpen => "file.open".into(),
            Self::FileSave => "file.save".into(),
            Self::FileSaveAs => "file.save-as".into(),
            Self::FileResimulate => "file.resimulate".into(),
        }
    }
}

/// Branch verbs (W1). They carry arguments, so they sit beside the keymap and are reached
/// from buttons and the palette by registry name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BranchCommand<'a> {
    /// Fork the current branch at the cursor tick under the given id.
    Fork(&'a str),
    Switch(&'a str),
    Seek(u32),
    RunTo(u32),
    /// Edit a state variable, parameter or policy of the current branch at the cursor tick:
    /// before any run when the cursor is 0 (ex ante), mid-run otherwise (ex post).
    Edit(EditKind, &'a str, f64),
}

impl<'a> BranchCommand<'a> {
    pub fn parse(line: &'a str) -> Option<Self> {
        let (verb, arg) = line.split_once(' ')?;
        let arg = arg.trim();
        if verb == "branch.edit" {
            let mut parts = arg.split_whitespace();
            let kind = match parts.next()? {
                "state" => EditKind::State,
                "param" => EditKind::Param,
                "policy" => EditKind::Policy,
                _ => return None,
            };
            let target = parts.next()?;
            let value = parts.next()?.parse().ok()?;
            return parts
                .next()
                .is_none()
                .then_some(Self::Edit(kind, target, value));
        }
        match verb {
            "branch.fork" if !arg.is_empty() => Some(Self::Fork(arg)),
            "branch.switch" if !arg.is_empty() => Some(Self::Switch(arg)),
            "time.seek" => arg.parse().ok().map(Self::Seek),
            "time.run-to" => arg.parse().ok().map(Self::RunTo),
            _ => None,
        }
    }
}

/// The standard keymap's Time and Map groups (0188), as chords in `chord`'s form.
pub const STANDARD: &[(&str, Command)] = &[
    ("Space", Command::TogglePause),
    ("1", Command::Speed(1)),
    ("2", Command::Speed(2)),
    ("3", Command::Speed(3)),
    ("4", Command::Speed(4)),
    ("5", Command::Speed(5)),
    ("+", Command::Faster),
    ("=", Command::Faster),
    ("-", Command::Slower),
    ("F5", Command::Run),
    ("Shift+F5", Command::Pause),
    ("F10", Command::Step),
    ("W", Command::Pan(0, -1)),
    ("A", Command::Pan(-1, 0)),
    ("S", Command::Pan(0, 1)),
    ("D", Command::Pan(1, 0)),
    ("Ctrl+=", Command::ZoomIn),
    ("Ctrl++", Command::ZoomIn),
    ("Ctrl+-", Command::ZoomOut),
    ("Ctrl+0", Command::ZoomReset),
    ("B", Command::ToggleBranches),
    ("F1", Command::TogglePedia),
    ("Ctrl+N", Command::FileNew),
    ("Ctrl+O", Command::FileOpen),
    ("Ctrl+S", Command::FileSave),
];

/// Commands reached from menus and the palette only: Ctrl+Shift+S is the keymap's fork (0188).
pub const UNBOUND: &[Command] = &[Command::FileSaveAs, Command::FileResimulate];

/// A chord as the keymap names it: modifiers in Ctrl, Alt, Shift order, then the key, with
/// letters upper case. Shift is dropped for printable keys, whose text already carries it.
pub fn chord(key: &str, ctrl: bool, alt: bool, shift: bool) -> String {
    let printable = key.chars().count() == 1;
    let mut out = String::new();
    for (on, name) in [
        (ctrl, "Ctrl+"),
        (alt, "Alt+"),
        (shift && !printable, "Shift+"),
    ] {
        if on {
            out.push_str(name);
        }
    }
    if printable {
        out.push_str(&key.to_uppercase());
    } else {
        out.push_str(key);
    }
    out
}

/// A command by its registry name, for buttons and menus.
pub fn by_name(name: &str) -> Option<Command> {
    STANDARD
        .iter()
        .map(|&(_, c)| c)
        .chain(UNBOUND.iter().copied())
        .find(|c| c.name() == name)
}

pub fn lookup(chord: &str) -> Option<Command> {
    STANDARD
        .iter()
        .find(|(c, _)| *c == chord)
        .map(|&(_, cmd)| cmd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_bindings_share_a_chord() {
        let mut chords: Vec<_> = STANDARD.iter().map(|(c, _)| *c).collect();
        chords.sort_unstable();
        let n = chords.len();
        chords.dedup();
        assert_eq!(chords.len(), n);
    }

    #[test]
    fn chords_normalise_case_and_modifier_order() {
        assert_eq!(chord("w", false, false, false), "W");
        assert_eq!(chord("W", false, false, true), "W");
        assert_eq!(chord("F5", false, false, true), "Shift+F5");
        assert_eq!(chord("Space", false, false, false), "Space");
        assert_eq!(chord("=", true, false, false), "Ctrl+=");
        assert_eq!(lookup(&chord(" ", false, false, false)), None);
        assert_eq!(lookup("Space"), Some(Command::TogglePause));
        assert_eq!(by_name("time.speed 4"), Some(Command::Speed(4)));
        assert_eq!(
            lookup(&chord("s", true, false, false)),
            Some(Command::FileSave)
        );
        assert_eq!(by_name("file.save-as"), Some(Command::FileSaveAs));
    }

    #[test]
    fn branch_verbs_parse_by_registry_name() {
        assert_eq!(
            BranchCommand::parse("branch.fork tariff"),
            Some(BranchCommand::Fork("tariff"))
        );
        assert_eq!(
            BranchCommand::parse("time.seek 12"),
            Some(BranchCommand::Seek(12))
        );
        assert_eq!(BranchCommand::parse("time.run-to x"), None);
        assert_eq!(BranchCommand::parse("branch.fork "), None);
    }

    #[test]
    fn names_are_unique() {
        let mut names: Vec<_> = STANDARD.iter().map(|(_, c)| c.name()).collect();
        names.sort_unstable();
        names.dedup();
        // Faster and zoom-in each have two chords.
        assert_eq!(names.len(), STANDARD.len() - 2);
    }
}
