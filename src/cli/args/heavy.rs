use std::ffi::OsString;

use clap::{Args, Subcommand};

use super::Print;

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub(crate) struct HeavyArgs {
    #[command(subcommand)]
    pub(crate) action: Option<HeavyAction>,
    #[arg(
        long,
        value_name = "SIZE",
        requires = "command",
        help = "Free memory the command needs, such as 3GB or 512MB [default: the Settings default]"
    )]
    pub(crate) memory: Option<String>,
    #[arg(long, conflicts_with = "command", help = "Print JSON instead of text")]
    pub(crate) json: bool,
    #[arg(last = true, value_name = "COMMAND", num_args = 1.., help = "The command and its arguments, after --")]
    pub(crate) command: Vec<OsString>,
}

impl HeavyArgs {
    pub(crate) fn runs(&self) -> bool {
        self.action.is_none() && !self.command.is_empty()
    }

    pub(crate) fn here(&self) -> bool {
        self.runs() || matches!(&self.action, Some(HeavyAction::Forget { command, .. }) if !command.is_empty())
    }
}

#[derive(Debug, Subcommand)]
pub(crate) enum HeavyAction {
    #[command(about = "Start a waiting command now, whatever the room")]
    Start {
        #[arg(value_name = "TURN", help = "The turn, as `cornercase heavy` lists it")]
        turn: u64,
        #[command(flatten)]
        print: Print,
    },
    #[command(about = "Forget what was measured, for one command or for all")]
    Forget {
        #[command(flatten)]
        print: Print,
        #[arg(
            last = true,
            value_name = "COMMAND",
            help = "The command whose figures to forget, after --; all without"
        )]
        command: Vec<OsString>,
    },
}
