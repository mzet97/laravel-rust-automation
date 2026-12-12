//! Durable workflow tables (`workflow_runs`, `workflow_steps`, `workflow_waits`,
//! `workflow_resumes`, `workflow_attributes`). Forward-only; never edit after release.

laravel::workflow::tables!();
