pub fn budget_log(step: &str, status: &str, detail: Option<&str>) {
    match detail {
        Some(d) => eprintln!("[BB] step={} status={} detail={}", step, status, d),
        None => eprintln!("[BB] step={} status={}", step, status),
    }
}
