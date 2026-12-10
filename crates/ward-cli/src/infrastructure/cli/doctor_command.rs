//! `ward doctor`: prints the diagnostic findings of the project, then whether Ward is up to date.

use super::check_command::{Environment, Services};
use super::emit;
use super::integrate_command::directory;
use crate::application::doctor::{DoctorService, UpdateCheck, UpdateNotice};
use crate::domain::doctor::Status;
use std::io::Write;
use std::path::Path;

const OK: i32 = 0;
const ERROR: i32 = 2;

/// The use cases of `ward doctor`.
pub struct DoctorServices {
    pub service: DoctorService,
    pub updates: UpdateCheck,
    /// The automatic notice that ends an interactive command.
    pub notice: UpdateNotice,
}

pub fn run(option: Option<&Path>, env: &Environment, services: &Services, out: &mut dyn Write) -> i32 {
    let doctor = &services.doctor;
    let mut findings = doctor.service.diagnose(&directory(env, option), &services.rules);
    findings.push(doctor.updates.finding());
    let text: String = findings.iter().map(|finding| format!("[{}] {:<13} {}\n", finding.status.name(), finding.name, finding.message)).collect();
    emit(out, &text);
    if findings.iter().any(|finding| finding.status == Status::Error) { ERROR } else { OK }
}
