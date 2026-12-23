//! Map clap RootCommand onto the public Command enum.

use std::ffi::OsStr;

use super::{
    CliError, Command, ConfigAction, ConfigArgs, ConfigCli, JobAction, RootCommand, ServeArgs,
    SubmitArgs,
};
use crate::api;

pub(super) fn command_from_root(command: RootCommand) -> Result<Command, CliError> {
    Ok(match command {
        RootCommand::Serve {
            data_dir,
            socket,
            tcp,
            http,
            grpc,
            transport,
            workers,
            foreground,
        } => {
            let transport = transport
                .as_deref()
                .map(|s| {
                    api::TransportKind::parse(s)
                        .ok_or_else(|| CliError::usage(format!("unknown transport: {s}")))
                })
                .transpose()?;
            Command::Serve(ServeArgs {
                data_dir,
                socket,
                tcp,
                http,
                grpc,
                transport,
                workers,
                foreground,
            })
        }
        RootCommand::Stop => Command::Stop,
        RootCommand::Ping => Command::Ping,
        RootCommand::Health => Command::Health,
        RootCommand::Submit {
            job,
            priority,
            restart,
            wait,
            json,
        } => {
            let stdin = job
                .as_ref()
                .is_some_and(|p| p.as_os_str() == OsStr::new("-"));
            Command::Submit(SubmitArgs {
                job: if stdin { None } else { job },
                stdin,
                priority,
                restart,
                wait,
                json,
            })
        }
        RootCommand::Queue => Command::Queue,
        RootCommand::Jobs => Command::Jobs,
        RootCommand::Job {
            action: JobAction::Info { id },
        } => Command::JobInfo { id },
        RootCommand::Watch { id } => Command::Watch { id },
        RootCommand::Events { id, follow } => Command::Events { id, follow },
        RootCommand::Logs { id, follow, stderr } => Command::Logs { id, follow, stderr },
        RootCommand::Artifacts { id } => Command::Artifacts { id },
        RootCommand::Cancel { id } => Command::Cancel { id },
        RootCommand::Top => Command::Top,
        RootCommand::Config { action } => Command::Config(ConfigArgs {
            action: match action {
                ConfigCli::List => ConfigAction::List,
                ConfigCli::Get { key } => ConfigAction::Get { key },
                ConfigCli::Set { key, value } => ConfigAction::Set { key, value },
                ConfigCli::Path => ConfigAction::Path,
            },
        }),
    })
}
