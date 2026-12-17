use indicatif::{ProgressBar, ProgressFinish, ProgressStyle};
use std::io::IsTerminal;
use std::time::Duration;

/// A spinner on stderr that shows work is happening while Pharos waits on the network.
/// It is hidden when stderr is not a terminal, so CI logs, pipes and `--json` stay clean,
/// and it clears itself when dropped, so an early return never leaves it on screen.
pub(crate) fn spinner(message: impl Into<String>) -> ProgressBar {
    if !std::io::stderr().is_terminal() {
        return ProgressBar::hidden();
    }
    let spinner = ProgressBar::new_spinner()
        .with_message(message.into())
        .with_finish(ProgressFinish::AndClear);
    spinner.set_style(
        ProgressStyle::with_template("{spinner:.cyan} {msg}")
            .expect("the spinner template is valid"),
    );
    spinner.enable_steady_tick(Duration::from_millis(80));
    spinner
}
