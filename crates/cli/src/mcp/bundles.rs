//! Tools that move profiles between files and folders: export, import and the profile folder.

use std::collections::BTreeMap;

use formwork_ops::{ImportChoice, Output, profile_store};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::mcp::Formwork;
use crate::mcp::results::{absolute, message, message_without_on_existing, reply};

/// Arguments of `export_profiles`.
#[derive(Deserialize, JsonSchema)]
struct ExportProfilesArgs {
    /// Ids of the profiles to export. Default: every installed profile.
    ids: Option<Vec<String>>,
    /// Absolute path of the file to write: a `.formwork-profile` package for one profile,
    /// a `.formwork-profiles` bundle for several (or when it ends so).
    output: String,
    /// Overwrite an existing file.
    force: Option<bool>,
}

/// Arguments of `import_profiles`.
#[derive(Deserialize, JsonSchema)]
struct ImportProfilesArgs {
    /// Absolute path of a `.formwork-profiles` bundle or a `.formwork-profile` package.
    path: String,
    /// What to do with each profile whose id is installed, by id: `replace`, `keep_both`
    /// (imported as `<id>-2`, named `<name> (2)`) or `skip`. A conflicting profile without
    /// a choice is not imported.
    choices: Option<BTreeMap<String, Choice>>,
    /// Write nothing: return the profiles of the file, each `new` or `installed` with both
    /// dates, and the outcome each would have with `choices`.
    dry_run: Option<bool>,
}

/// What `import_profiles` does with a profile whose id is installed.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Choice {
    Replace,
    KeepBoth,
    Skip,
}

impl From<Choice> for ImportChoice {
    fn from(choice: Choice) -> ImportChoice {
        match choice {
            Choice::Replace => ImportChoice::Replace,
            Choice::KeepBoth => ImportChoice::KeepBoth,
            Choice::Skip => ImportChoice::Skip,
        }
    }
}

/// Arguments of `profile_folder`.
#[derive(Deserialize, JsonSchema)]
struct ProfileFolderArgs {
    /// Absolute path of the folder to use from now on, as it is; it is created when
    /// missing. The profiles of the current folder stay where they are.
    set: Option<String>,
    /// Go back to the default folder (not with `set`).
    reset: Option<bool>,
    /// With `set` or `reset`: copy the profiles of the current folder into the new one.
    copy: Option<bool>,
    /// With `set` or `reset`: copy them, check each copy, then delete the originals (not
    /// with `copy`).
    r#move: Option<bool>,
    /// With `copy` or `move`, for every id both folders hold that `choices` does not name:
    /// `replace` (the current profile wins) or `keep` (the new folder's stays). Without a
    /// choice, such ids change nothing and are returned in `conflicts`.
    on_conflict: Option<ConflictChoice>,
    /// With `copy` or `move`, the choice for each id both folders hold, by id: `replace` or
    /// `keep`, as `choices` of `import_profiles`.
    choices: Option<BTreeMap<String, ConflictChoice>>,
}

/// What `profile_folder` does with a profile id that both folders hold.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum ConflictChoice {
    Replace,
    Keep,
}

impl From<ConflictChoice> for formwork_ops::OnConflict {
    fn from(choice: ConflictChoice) -> formwork_ops::OnConflict {
        match choice {
            ConflictChoice::Replace => formwork_ops::OnConflict::Replace,
            ConflictChoice::Keep => formwork_ops::OnConflict::Keep,
        }
    }
}

#[tool_router(router = bundles_tools, vis = "pub(super)")]
impl Formwork {
    #[tool(
        description = "Write installed profiles to a file: one profile as a .formwork-profile package, several (or all, without ids) as a .formwork-profiles bundle. Returns the ids written."
    )]
    fn export_profiles(
        &self,
        Parameters(args): Parameters<ExportProfilesArgs>,
    ) -> Result<CallToolResult, String> {
        let exported = formwork_ops::export_profiles(
            &profile_store(),
            args.ids.as_deref(),
            &absolute(&args.output)?,
            args.force.unwrap_or(false),
        )
        .map_err(message_without_on_existing)?;
        Ok(reply(Some("ids"), exported))
    }

    #[tool(
        description = "Install the profiles of a .formwork-profiles bundle or a .formwork-profile package. A profile whose id is installed follows its choice (replace, keep_both, skip); without one it is not imported. Returns each profile with installed_as and its outcome (added, replaced, kept_both, skipped, conflict). With dry_run, writes nothing: profiles lists the profiles of the file with their status (new or installed) and both modification dates, and planned gives what the import would do with the same choices (id, installed_as, outcome, custom_theme), as CLI profile import --dry-run."
    )]
    fn import_profiles(
        &self,
        Parameters(args): Parameters<ImportProfilesArgs>,
    ) -> Result<CallToolResult, String> {
        let store = profile_store();
        let file = absolute(&args.path)?;
        let choices = args
            .choices
            .unwrap_or_default()
            .into_iter()
            .map(|(id, choice)| (id, choice.into()))
            .collect();
        if args.dry_run.unwrap_or(false) {
            let entries = formwork_ops::read_bundle(&store, &file).map_err(message)?;
            let planned = formwork_ops::plan_import(&store, &file, &choices).map_err(message)?;
            let value = serde_json::json!({ "profiles": entries.value, "planned": planned.value });
            let warnings = [entries.warnings, planned.warnings].concat();
            return Ok(reply(None, Output { value, warnings }));
        }
        let imported = formwork_ops::import_profiles(&store, &file, &choices).map_err(message)?;
        Ok(reply(Some("profiles"), imported))
    }

    #[tool(
        description = "Read, change or reset the profile folder, as `formwork profile dir`. Without arguments, returns dir, the folder in use. With set (an absolute path), uses that folder from now on, as it is; it is created when missing, and the profiles of the current folder stay where they are. With reset: true, goes back to the default folder. With copy (or move, which deletes the originals once each copy is checked), the profiles of the current folder go to the new one first; an id both folders hold changes nothing and is returned in conflicts unless choices gives each id replace (the current profile wins) or keep (the new folder's stays), as import_profiles does, or on_conflict does for every id left. Returns dir, copied and conflicts."
    )]
    fn profile_folder(
        &self,
        Parameters(args): Parameters<ProfileFolderArgs>,
    ) -> Result<CallToolResult, String> {
        let mut warnings = Vec::new();
        let reset = args.reset.unwrap_or(false);
        let folder = args.set.as_deref().map(absolute).transpose()?;
        if folder.is_some() && reset {
            return Err("give `set` or `reset`, not both".into());
        }
        let mode = match (args.copy.unwrap_or(false), args.r#move.unwrap_or(false)) {
            (true, true) => return Err("give `copy` or `move`, not both".into()),
            (true, false) => formwork_ops::FolderMode::Copy,
            (false, true) => formwork_ops::FolderMode::Move,
            (false, false) => formwork_ops::FolderMode::UseAsIs,
        };
        let choosing = args.on_conflict.is_some() || args.choices.is_some();
        if (mode != formwork_ops::FolderMode::UseAsIs || choosing) && folder.is_none() && !reset {
            return Err("`copy`, `move`, `choices` and `on_conflict` need `set` or `reset`".into());
        }
        if choosing && mode == formwork_ops::FolderMode::UseAsIs {
            return Err("`choices` and `on_conflict` need `copy` or `move`".into());
        }
        let default = args
            .on_conflict
            .map_or(formwork_ops::OnConflict::Ask, Into::into);
        let choices = args
            .choices
            .unwrap_or_default()
            .into_iter()
            .map(|(id, choice)| (id, choice.into()))
            .collect();
        let mut copied = Vec::new();
        let mut conflicts = Vec::new();
        if folder.is_some() || reset {
            let store = profile_store();
            let changed = formwork_ops::change_profiles_dir(
                &formwork_ops::formwork_home(),
                &store,
                folder.as_deref(),
                mode,
                &choices,
                default,
            )
            .map_err(message)?;
            match changed.value {
                formwork_ops::FolderChange::Changed { copied: ids, .. } => copied = ids,
                formwork_ops::FolderChange::Conflicts { ids } => conflicts = ids,
            }
            warnings = changed.warnings;
        }
        let dir = profile_store().dir().map_err(message)?;
        let value = serde_json::json!({ "dir": dir, "copied": copied, "conflicts": conflicts });
        Ok(reply(None, Output { value, warnings }))
    }
}
