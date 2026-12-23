//! The stop signal (DLV-7.2): `SIGTERM` on Linux and macOS, `CTRL_BREAK_EVENT` on Windows, and
//! the interrupt of a terminal on both.

/// The signals that stop the program, listened to since it was made.
pub struct StopSignal {
    #[cfg(unix)]
    signals: [tokio::signal::unix::Signal; 2],
    #[cfg(windows)]
    signals: (tokio::signal::windows::CtrlBreak, tokio::signal::windows::CtrlC),
}

impl StopSignal {
    /// Listen from now on, inside a runtime of tokio.
    #[cfg(unix)]
    pub fn listen() -> std::io::Result<Self> {
        use tokio::signal::unix::{SignalKind, signal};
        let signals = [signal(SignalKind::terminate())?, signal(SignalKind::interrupt())?];
        Ok(Self { signals })
    }

    /// Listen from now on, inside a runtime of tokio.
    #[cfg(windows)]
    pub fn listen() -> std::io::Result<Self> {
        use tokio::signal::windows::{ctrl_break, ctrl_c};
        Ok(Self {
            signals: (ctrl_break()?, ctrl_c()?),
        })
    }

    /// Wait until one of the signals comes.
    pub async fn received(&mut self) {
        std::future::poll_fn(|context| {
            #[cfg(unix)]
            let (stop, interrupt) = {
                let [stop, interrupt] = &mut self.signals;
                (stop.poll_recv(context), interrupt.poll_recv(context))
            };
            #[cfg(windows)]
            let (stop, interrupt) = (self.signals.0.poll_recv(context), self.signals.1.poll_recv(context));
            if stop.is_ready() || interrupt.is_ready() {
                std::task::Poll::Ready(())
            } else {
                std::task::Poll::Pending
            }
        })
        .await;
    }
}
