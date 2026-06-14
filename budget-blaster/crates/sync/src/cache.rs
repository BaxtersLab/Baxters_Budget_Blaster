use core::config::AppConfig;
use core::error::BudgetError;
use std::path::Path;

pub fn ensure_cache_dir(config: &AppConfig) -> Result<(), BudgetError> {
    std::fs::create_dir_all(&config.paths.cache_dir)?;
    Ok(())
}

pub fn write_cache_entry(
    config: &AppConfig,
    account_name: &str,
    content: &str,
) -> Result<(), BudgetError> {
    let filename = format!("{}.txt", sanitize(account_name));
    let path = Path::new(&config.paths.cache_dir).join(filename);
    std::fs::write(path, content)?;
    Ok(())
}

pub fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            ' ' | '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c => c,
        })
        .collect()
}
