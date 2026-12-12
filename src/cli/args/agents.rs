use clap::{Args, Subcommand};

use super::changes::Where;
use super::{BootArg, Print};

#[derive(Debug, Args)]
pub(crate) struct AgentsArgs {
    #[command(subcommand)]
    pub(crate) action: AgentsAction,
}

#[derive(Debug, Args)]
pub(crate) struct Sleepers {
    #[command(flatten)]
    pub(crate) place: Where,
    #[arg(long, value_name = "ID", help = "Only the agents of this tab")]
    pub(crate) tab: Option<u64>,
    #[arg(long = "pane", value_name = "ID", help = "Only this pane; give it again for more")]
    pub(crate) panes: Vec<u64>,
    #[command(flatten)]
    pub(crate) print: Print,
    #[command(flatten)]
    pub(crate) boot: BootArg,
}

#[derive(Debug, Subcommand)]
pub(crate) enum AgentsAction {
    #[command(about = "Close the tabs of a workspace that run agents, to reopen them later")]
    Close {
        #[command(flatten)]
        place: Where,
        #[arg(long, help = "Say what would close and close nothing")]
        check: bool,
        #[arg(long, help = "Close even agents that are working or cannot resume, and the other panes of their tabs")]
        force: bool,
        #[command(flatten)]
        print: Print,
        #[command(flatten)]
        boot: BootArg,
    },
    #[command(
        about = "Reopen the closed agents of a workspace, each in its own conversation, and start again a running flow's roles whose agent exited"
    )]
    Reopen {
        #[command(flatten)]
        place: Where,
        #[command(flatten)]
        print: Print,
        #[command(flatten)]
        boot: BootArg,
    },
    #[command(about = "Forget the closed agents of a workspace, after asking")]
    Forget {
        #[command(flatten)]
        place: Where,
        #[arg(short, long, help = "Forget without asking")]
        yes: bool,
        #[command(flatten)]
        print: Print,
        #[command(flatten)]
        boot: BootArg,
    },
    #[command(
        about = "Put idle agents to sleep: their processes end and they come back in their own conversation when woken"
    )]
    Sleep(Sleepers),
    #[command(about = "Wake sleeping agents, each in its own conversation")]
    Wake(Sleepers),
}

impl AgentsAction {
    pub(crate) fn boot(&self) -> &BootArg {
        match self {
            Self::Close { boot, .. } | Self::Reopen { boot, .. } | Self::Forget { boot, .. } => boot,
            Self::Sleep(sleepers) | Self::Wake(sleepers) => &sleepers.boot,
        }
    }
}
