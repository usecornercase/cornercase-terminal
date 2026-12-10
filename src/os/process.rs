use std::io;
use std::ops::{Deref, DerefMut};
use std::process::{Child, Command};

#[cfg(unix)]
pub(crate) use imp::kill_process_group;
pub(crate) use imp::{
    CommandExt, ExitStatusExt, Lineage, Pid, Signal, alive, askable, end_as, kill_process, launch_folder,
    leave_launch_folder, on_end_signal, on_stop_signal, run_through, setsid, spawn_detached,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ended {
    Code(i32),
    #[cfg_attr(not(unix), expect(dead_code, reason = "a Windows process ends with a code only"))]
    Signal(i32),
}

fn code_byte(code: i32) -> u8 {
    match u8::try_from(code & 0xff) {
        Ok(0) if code != 0 => 1,
        Ok(byte) => byte,
        Err(_) => 1,
    }
}

pub(crate) struct Grouped {
    child: Child,
    job: imp::Job,
}

impl Grouped {
    pub(crate) fn spawn(command: &mut Command) -> io::Result<Self> {
        let child = command.process_group(0).spawn()?;
        let job = imp::Job::of(&child);
        Ok(Self { child, job })
    }

    pub(crate) fn signal(&self, signal: Signal) -> bool {
        self.job.signal(signal)
    }
}

impl Deref for Grouped {
    type Target = Child;

    fn deref(&self) -> &Child {
        &self.child
    }
}

impl DerefMut for Grouped {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.child
    }
}

#[cfg(unix)]
mod imp {
    use std::io;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command};
    use std::thread;

    use rustix::io::Errno;
    use rustix::process::{getpriority_process, setpriority_process, test_kill_process};
    use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
    use signal_hook::iterator::Signals;

    use super::{Ended, code_byte};

    pub(crate) use rustix::process::{Pid, Signal, kill_process, kill_process_group, setsid};
    pub(crate) use std::os::unix::process::{CommandExt, ExitStatusExt};

    pub(crate) fn alive(pid: i32) -> bool {
        Pid::from_raw(pid).is_some_and(|pid| !matches!(test_kill_process(pid), Err(Errno::SRCH)))
    }

    pub(crate) fn askable(_pid: i32) -> bool {
        true
    }

    pub(crate) struct Job(Option<Pid>);

    impl Job {
        pub(crate) fn of(child: &Child) -> Self {
            Self(i32::try_from(child.id()).ok().and_then(Pid::from_raw))
        }

        pub(crate) fn signal(&self, signal: Signal) -> bool {
            self.0.is_some_and(|group| kill_process_group(group, signal).is_ok())
        }
    }

    #[derive(Debug)]
    pub(crate) struct Lineage;

    impl Lineage {
        pub(crate) fn spawn(command: &mut Command) -> io::Result<(Child, Self)> {
            adopt_orphans(command);
            Ok((command.spawn()?, Self))
        }

        #[expect(clippy::unused_self, reason = "it keeps the Windows signature, where a job holds processes")]
        pub(crate) fn holds(&self, _pid: i32) -> bool {
            false
        }

        #[expect(clippy::unused_self, reason = "it keeps the Windows signature, where ending kills the job")]
        pub(crate) fn end(&self) {}
    }

    #[cfg(target_os = "linux")]
    fn adopt_orphans(command: &mut Command) {
        unsafe {
            command.pre_exec(|| {
                let _ = rustix::process::set_child_subreaper(Pid::from_raw(1));
                Ok(())
            });
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn adopt_orphans(_command: &mut Command) {}

    pub(crate) fn on_stop_signal(stop: impl FnOnce() + Send + 'static) -> io::Result<()> {
        on_signals(&[SIGTERM, SIGINT, SIGHUP], |signal| signal != SIGHUP, stop)
    }

    pub(crate) fn on_end_signal(stop: impl FnOnce() + Send + 'static) -> io::Result<()> {
        on_signals(&[SIGTERM, SIGINT, SIGHUP, SIGQUIT], |_| true, stop)
    }

    fn on_signals(
        signals: &[i32],
        ends: impl FnMut(i32) -> bool + Send + 'static,
        stop: impl FnOnce() + Send + 'static,
    ) -> io::Result<()> {
        let mut signals = Signals::new(signals)?;
        thread::spawn(move || {
            if signals.forever().any(ends) {
                stop();
            }
        });
        Ok(())
    }

    pub(crate) fn spawn_detached(command: &mut Command) -> io::Result<Child> {
        command.spawn()
    }

    pub(crate) fn run_through(command: &mut Command, nice: Option<i32>) -> io::Result<Ended> {
        if let Some(nice) = nice {
            lower(command, nice);
        }
        let signals = Signals::new([SIGTERM, SIGHUP, SIGINT, SIGQUIT])?;
        let handle = signals.handle();
        let child = command.spawn();
        let mut child = match child {
            Ok(child) => child,
            Err(error) => {
                handle.close();
                return Err(error);
            }
        };
        let forwarding = forward(signals, i32::try_from(child.id()).ok().and_then(Pid::from_raw));
        let status = child.wait();
        handle.close();
        let _ = forwarding.join();
        let status = status?;
        Ok(status.code().map_or_else(|| Ended::Signal(status.signal().unwrap_or(SIGTERM)), Ended::Code))
    }

    fn lower(command: &mut Command, nice: i32) {
        unsafe {
            command.pre_exec(move || {
                if getpriority_process(None).is_ok_and(|now| now < nice) {
                    let _ = setpriority_process(None, nice);
                }
                Ok(())
            });
        }
    }

    fn forward(mut signals: Signals, child: Option<Pid>) -> thread::JoinHandle<()> {
        thread::spawn(move || {
            let Some(child) = child else { return };
            for sent in signals.forever().filter_map(passed_on) {
                let _ = kill_process(child, sent);
            }
        })
    }

    fn passed_on(signal: i32) -> Option<Signal> {
        match signal {
            SIGTERM => Some(Signal::TERM),
            SIGHUP => Some(Signal::HUP),
            _ => None,
        }
    }

    pub(crate) fn end_as(ended: Ended) -> u8 {
        match ended {
            Ended::Code(code) => code_byte(code),
            Ended::Signal(signal) => {
                let _ = signal_hook::low_level::emulate_default_handler(signal);
                code_byte(128 + signal)
            }
        }
    }

    #[expect(clippy::unnecessary_wraps, reason = "it keeps the Windows signature, where moving can fail")]
    pub(crate) fn leave_launch_folder(_to: &Path) -> io::Result<()> {
        Ok(())
    }

    pub(crate) fn launch_folder() -> Option<PathBuf> {
        std::env::current_dir().ok()
    }
}

#[cfg(windows)]
mod windows;

#[cfg(windows)]
use windows as imp;

#[cfg(test)]
mod tests;
