//! `formwork profile dir`: shows or changes the folder of the installed profiles.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, ValueEnum};
use formwork_ops::{Error, FolderMode, OnConflict, ProfileStore};

use crate::output::{plain, report};

/// `--on-conflict` values of `profile dir`.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum ConflictArg {
    Replace,
    Keep,
}

impl From<ConflictArg> for OnConflict {
    fn from(choice: ConflictArg) -> OnConflict {
        match choice {
            ConflictArg::Replace => OnConflict::Replace,
            ConflictArg::Keep => OnConflict::Keep,
        }
    }
}

/// Parses a `--conflict ID=replace|keep` value.
fn conflict_choice(text: &str) -> Result<(String, ConflictArg), String> {
    let (id, choice) = text
        .split_once('=')
        .ok_or("expected ID=replace or ID=keep")?;
    let choice =
        ConflictArg::from_str(choice, true).map_err(|_| "the choice is replace or keep")?;
    Ok((id.to_owned(), choice))
}

/// The change `profile dir` makes; none prints the folder in use.
#[derive(Args)]
pub(crate) struct DirArgs {
    /// Use this folder from now on, as it is; it is created when missing.
    #[arg(long, value_name = "PATH", conflicts_with = "reset")]
    set: Option<PathBuf>,
    /// Go back to the default folder.
    #[arg(long)]
    reset: bool,
    /// Copy the profiles of the current folder into the new one first.
    #[arg(long, conflicts_with = "move_profiles")]
    copy: bool,
    /// Copy them, check each copy, then delete the originals.
    #[arg(long = "move", id = "move_profiles")]
    move_profiles: bool,
    /// With --copy or --move, for every id both folders hold: replace (the current
    /// profile wins) or keep (the new folder's stays). Default: change nothing and
    /// list the ids.
    #[arg(long, value_enum)]
    on_conflict: Option<ConflictArg>,
    /// With --copy or --move, the choice for one id both folders hold, `ID=replace` or
    /// `ID=keep`; it wins over --on-conflict. Repeat it for several ids.
    #[arg(long = "conflict", value_name = "ID=CHOICE", value_parser = conflict_choice)]
    conflicts: Vec<(String, ConflictArg)>,
}

/// `profile dir`: changes the profile folder when asked to, then prints the one in use.
pub(crate) fn run_dir(store: &ProfileStore, args: DirArgs, json: bool) -> Result<ExitCode, Error> {
    let DirArgs {
        set,
        reset,
        copy,
        move_profiles,
        on_conflict,
        conflicts,
    } = args;
    let mode = match (copy, move_profiles) {
        (true, _) => FolderMode::Copy,
        (_, true) => FolderMode::Move,
        _ => FolderMode::UseAsIs,
    };
    let changing = set.is_some() || reset;
    let choosing = on_conflict.is_some() || !conflicts.is_empty();
    if (mode != FolderMode::UseAsIs || choosing) && !changing {
        return Err(Error::Profile(
            "--copy, --move and the conflict choices need --set or --reset".into(),
        ));
    }
    if choosing && mode == FolderMode::UseAsIs {
        return Err(Error::Profile(
            "the conflict choices need --copy or --move".into(),
        ));
    }
    if changing {
        let all = on_conflict.map_or(OnConflict::Ask, OnConflict::from);
        let choices = conflicts
            .into_iter()
            .map(|(id, choice)| (id, choice.into()))
            .collect();
        let changed = formwork_ops::change_profiles_dir(
            &formwork_ops::formwork_home(),
            store,
            set.as_deref(),
            mode,
            &choices,
            all,
        )?;
        if let formwork_ops::FolderChange::Conflicts { ids } = changed.value {
            return Err(Error::Profile(format!(
                "both folders hold {}: nothing was changed; choose each with --conflict ID=replace (the current profile wins) or ID=keep (the new folder's stays), or all with --on-conflict",
                ids.join(", ")
            )));
        }
    }
    Ok(report(json, plain(store.dir()?), |dir| {
        format!("{}\n", dir.display())
    }))
}
