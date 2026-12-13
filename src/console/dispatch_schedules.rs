use laravel::console::{Console, command};

use crate::actions::triggers::dispatch_due_schedules;

/// Dispatch all due active workflow cron schedules across organizations.
#[command("workflow:dispatch-schedules")]
pub async fn dispatch_schedules(console: &mut Console) -> laravel::Result<()> {
    let now_secs = laravel::now().timestamp().as_second();
    let count = dispatch_due_schedules(now_secs).await?;
    console.info(format!(
        "Dispatched {count} scheduled workflow execution(s)."
    ));
    Ok(())
}
