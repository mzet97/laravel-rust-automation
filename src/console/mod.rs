pub mod automation_cli;
pub mod dispatch_schedules;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("workflow:recover").every_five_minutes();
    schedule
        .command("workflow:dispatch-schedules")
        .every_minute();
    schedule.command("workflow:prune").daily();
}
