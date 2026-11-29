//! Module for parsing and managing Docker Compose projects.
//!
//! Provides utilities for reading `.env` files, discovering project
//! structures, and extracting image definitions.

pub mod dependencies;

use std::env;
use std::path::Path;

/// Generates the arguments for loading environment files in precedence order.
///
/// Order:
/// 1. `.env`
/// 2. `.env.local`
/// 3. Any other `.env*` files (sorted alphabetically)
///
/// If `COMPOSE_ENV_FILES` is set, returns an empty list (delegates to docker-compose default or env var).
pub fn get_env_file_args(project_dir: &Path) -> Vec<String> {
    if env::var("COMPOSE_ENV_FILES").is_ok() {
        return Vec::new();
    }

    let mut args = Vec::new();
    let mut others = Vec::new();

    let env_path = project_dir.join(".env");
    let local_path = project_dir.join(".env.local");

    // Scan directory for other .env* files
    if let Ok(entries) = std::fs::read_dir(project_dir) {
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_file() {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    if name.starts_with(".env") && name != ".env" && name != ".env.local" {
                        others.push(name.to_string());
                    }
                }
            }
        }
    }

    others.sort();

    if env_path.exists() {
        args.push("--env-file".to_string());
        args.push(".env".to_string());
    }

    if local_path.exists() {
        args.push("--env-file".to_string());
        args.push(".env.local".to_string());
    }

    for name in others {
        args.push("--env-file".to_string());
        args.push(name);
    }

    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::sync::Mutex;
    use tempfile::tempdir;

    // Mutex to ensure tests running in parallel don't interfere with each other
    // when modifying environment variables.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn test_no_env_files() {
        let _guard = ENV_LOCK.lock().unwrap();
        // Ensure env var is not set
        env::remove_var("COMPOSE_ENV_FILES");

        let dir = tempdir().unwrap();
        let args = get_env_file_args(dir.path());
        assert!(args.is_empty());
    }

    #[test]
    fn test_standard_env_file() {
        let _guard = ENV_LOCK.lock().unwrap();
        env::remove_var("COMPOSE_ENV_FILES");

        let dir = tempdir().unwrap();
        File::create(dir.path().join(".env")).unwrap();
        
        let args = get_env_file_args(dir.path());
        assert_eq!(args, vec!["--env-file", ".env"]);
    }

    #[test]
    fn test_env_local_file() {
        let _guard = ENV_LOCK.lock().unwrap();
        env::remove_var("COMPOSE_ENV_FILES");

        let dir = tempdir().unwrap();
        File::create(dir.path().join(".env.local")).unwrap();
        
        let args = get_env_file_args(dir.path());
        assert_eq!(args, vec!["--env-file", ".env.local"]);
    }

    #[test]
    fn test_priority_env_over_local() {
        let _guard = ENV_LOCK.lock().unwrap();
        env::remove_var("COMPOSE_ENV_FILES");

        let dir = tempdir().unwrap();
        File::create(dir.path().join(".env")).unwrap();
        File::create(dir.path().join(".env.local")).unwrap();
        
        let args = get_env_file_args(dir.path());
        // .env must come before .env.local
        assert_eq!(args, vec!["--env-file", ".env", "--env-file", ".env.local"]);
    }

    #[test]
    fn test_multiple_env_files_ordering() {
        let _guard = ENV_LOCK.lock().unwrap();
        env::remove_var("COMPOSE_ENV_FILES");

        let dir = tempdir().unwrap();
        File::create(dir.path().join(".env")).unwrap();
        File::create(dir.path().join(".env.local")).unwrap();
        File::create(dir.path().join(".env.zeta")).unwrap();
        File::create(dir.path().join(".env.alpha")).unwrap();

        let args = get_env_file_args(dir.path());
        // Expected order: .env, .env.local, then alphabetical (.env.alpha, .env.zeta)
        assert_eq!(args, vec![
            "--env-file", ".env",
            "--env-file", ".env.local",
            "--env-file", ".env.alpha",
            "--env-file", ".env.zeta"
        ]);
    }

    #[test]
    fn test_only_custom_env_files() {
        let _guard = ENV_LOCK.lock().unwrap();
        env::remove_var("COMPOSE_ENV_FILES");

        let dir = tempdir().unwrap();
        File::create(dir.path().join(".env.b")).unwrap();
        File::create(dir.path().join(".env.a")).unwrap();

        let args = get_env_file_args(dir.path());
        assert_eq!(args, vec![
            "--env-file", ".env.a",
            "--env-file", ".env.b"
        ]);
    }

    #[test]
    fn test_ignores_non_env_files() {
        let _guard = ENV_LOCK.lock().unwrap();
        env::remove_var("COMPOSE_ENV_FILES");

        let dir = tempdir().unwrap();
        File::create(dir.path().join(".env")).unwrap();
        File::create(dir.path().join("other.txt")).unwrap();
        File::create(dir.path().join("env.wrong")).unwrap(); // doesn't start with .

        let args = get_env_file_args(dir.path());
        assert_eq!(args, vec!["--env-file", ".env"]);
    }

    #[test]
    fn test_ignores_directories() {
        let _guard = ENV_LOCK.lock().unwrap();
        env::remove_var("COMPOSE_ENV_FILES");

        let dir = tempdir().unwrap();
        File::create(dir.path().join(".env")).unwrap();
        std::fs::create_dir(dir.path().join(".env.dir")).unwrap();

        let args = get_env_file_args(dir.path());
        assert_eq!(args, vec!["--env-file", ".env"]);
    }

    #[test]
    fn test_compose_env_files_var_set() {
        let _guard = ENV_LOCK.lock().unwrap();
        let dir = tempdir().unwrap();
        File::create(dir.path().join(".env")).unwrap();
        
        env::set_var("COMPOSE_ENV_FILES", "something");
        let args = get_env_file_args(dir.path());
        env::remove_var("COMPOSE_ENV_FILES");

        assert!(args.is_empty());
    }
}


