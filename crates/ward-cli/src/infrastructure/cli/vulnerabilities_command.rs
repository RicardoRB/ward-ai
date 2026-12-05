//! `ward vulnerabilities update`: downloads or refreshes the advisory database of each ecosystem
//! of the project.

use super::check_command::{Environment, Services};
use super::emit;
use crate::domain::paths;
use std::io::Write;
use std::path::Path;

const OK: i32 = 0;
const ERROR: i32 = 2;

pub fn run(directory: Option<&Path>, env: &Environment, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let start = paths::normalize(&env.directory.join(directory.unwrap_or_else(|| Path::new("."))));
    let Some(project) = services.check.find_project(&start) else {
        emit(err, &format!("ward vulnerabilities update: No supported project detected in {}\n", start.display()));
        return ERROR;
    };
    match services.vulnerabilities.update(&project) {
        Ok(updates) => {
            for update in updates {
                let state = if update.changed { "updated" } else { "unchanged" };
                emit(out, &format!("{}: {state}, data of {}\n", update.ecosystem, update.data_date));
            }
            OK
        }
        Err(message) => {
            emit(err, &format!("ward vulnerabilities update: {message}\n"));
            ERROR
        }
    }
}
