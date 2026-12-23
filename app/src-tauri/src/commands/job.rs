//! The work the app hands to its CLI, in a helper process ([`formwork_ops::job`]). A helper
//! that still runs when the app quits, even killed, sees it, stops its engines and exits.

use std::path::{Path, PathBuf};

use formwork_ops::job::{Failure, Job, NoHelper, run};
use formwork_ops::{Cancel, Output};
use serde::de::DeserializeOwned;

/// Runs `job` in a helper of the app's CLI `cli`, so the app process never loads the
/// conversion engines, on the Formwork folder `home`. A CLI that is missing, cannot start,
/// crashes or has another version fails the job with a message that says which
/// (`error.helper`); nothing runs the job in its place.
pub(crate) fn run_job<T: DeserializeOwned>(
    cli: Option<&Path>,
    home: &Path,
    job: &Job,
) -> Result<Output<T>, Failure> {
    let ran = match cli {
        Some(cli) => run(cli, home, job, &Cancel::default()),
        None => Err(NoHelper(
            "the app cannot tell the folder it is installed in, where its formwork command line is"
                .to_owned(),
        )),
    };
    ran.unwrap_or_else(|none| Err(none.into()))
}

/// The `formwork` CLI that draws the Mermaid diagrams of the app's conversions and checks:
/// the one installed with the app ([`formwork_ops::diagram::installed_cli`]), never one
/// found on `PATH`. `None` leaves each diagram as code, with a warning (MER-02).
#[derive(Debug, Clone, Default)]
pub struct DiagramCli(pub Option<PathBuf>);

/// The `formwork` CLI that runs the app's conversions, checks and preview renders
/// ([`run_job`]): the one installed with the app
/// ([`formwork_ops::diagram::installed_cli`]), never one found on `PATH`. A conversion
/// still draws its diagrams and compiles its theme PDF with the [`DiagramCli`]; both are
/// the same program in the app. `None`, when the OS cannot say where the app is, fails the
/// jobs with a message.
#[derive(Debug, Clone, Default)]
pub struct JobCli(pub Option<PathBuf>);
