use crate::core::Context;
use crate::systemd::service::get_compose_dir;
use anyhow::Result;
use std::os::unix::process::CommandExt;
use std::process::Command;

pub fn run_service(ctx: &Context, name: Option<&str>) -> Result<()> {
    let name = name.unwrap_or(".");
    let project_dir = get_compose_dir(ctx, name);

    let mut cmd = Command::new("docker");
    cmd.arg("compose");
    cmd.args(crate::compose::get_env_file_args(&project_dir));

    let err = cmd
        .arg("up")
        .arg("-d")
        .current_dir(project_dir)
        .exec();

    Err(anyhow::anyhow!("Failed to exec docker compose: {}", err))
}

pub fn stop_service(ctx: &Context, service: Option<&str>) -> Result<()> {
    let service = service.unwrap_or(".");
    let dir = get_compose_dir(ctx, service);
    
    let mut cmd = Command::new("docker");
    cmd.arg("compose");
    cmd.args(crate::compose::get_env_file_args(&dir));

    let err = cmd
        .args(["down", "--remove-orphans"])
        .current_dir(&dir)
        .exec();

    Err(anyhow::anyhow!("Failed to execute docker compose: {}", err))
}
