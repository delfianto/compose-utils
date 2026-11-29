//! Logic for the `stats` command.

use crate::core::Context;
use anyhow::{Context as _, Result};
use colored::Colorize;
use comfy_table::presets::NOTHING;
use comfy_table::*;
use serde::Deserialize;
use std::collections::BTreeMap;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DockerStats {
    #[serde(rename = "ID")]
    id: String,
    name: String,
    #[serde(rename = "CPUPerc")]
    cpu_perc: String,
    mem_usage: String,
    #[serde(rename = "MemPerc")]
    mem_perc: String,
    #[serde(rename = "NetIO")]
    net_io: String,
    #[serde(rename = "BlockIO")]
    block_io: String,
    #[serde(rename = "PIDs")]
    pids: String,
}

/// Executes the `stats` command to show resource usage statistics.
pub async fn run_stats(_ctx: &Context, services: &[String]) -> Result<()> {
    let mut cmd = Command::new("docker");
    cmd.arg("stats").arg("--format").arg("{{json .}}");

    if !services.is_empty() {
        for service in services {
            cmd.arg(service);
        }
    }

    let mut child = cmd
        .stdout(std::process::Stdio::piped())
        .spawn()
        .context("Failed to execute docker stats")?;

    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout).lines();

    let mut stats_map: BTreeMap<String, DockerStats> = BTreeMap::new();
    let mut sys = System::new_with_specifics(
        RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing().with_cpu_usage())
            .with_memory(MemoryRefreshKind::nothing().with_ram().with_swap()),
    );

    // Clear screen and hide cursor
    print!("\x1B[2J\x1B[H\x1B[?25l");
    std::io::Write::flush(&mut std::io::stdout())?;

    let ansi_escape = regex::Regex::new(r"\x1B\[[0-9;]*[a-zA-Z]").unwrap();

    loop {
        tokio::select! {
            line_res = reader.next_line() => {
                match line_res {
                    Ok(Some(line)) => {
                        let clean_line = ansi_escape.replace_all(&line, "").to_string();
                        let clean_line = clean_line.trim();

                        if clean_line.is_empty() {
                            continue;
                        }

                        if let Ok(stats) = serde_json::from_str::<DockerStats>(clean_line) {
                            stats_map.insert(stats.name.clone(), stats);
                            sys.refresh_cpu_usage();
                            sys.refresh_memory();
                            render_all(&stats_map, &sys);
                        }
                    }
                    _ => break,
                }
            }
            _ = tokio::signal::ctrl_c() => {
                break;
            }
        }
    }

    // Show cursor and move to end
    println!("\x1B[?25h");

    Ok(())
}

fn render_all(stats_map: &BTreeMap<String, DockerStats>, sys: &System) {
    // Move cursor to top
    print!("\x1B[H");

    render_summary(stats_map, sys);
    println!(); // Line break after system stats
    render_table(stats_map);

    // Clear from cursor to end of screen
    print!("\x1B[J");
    let _ = std::io::Write::flush(&mut std::io::stdout());
}

fn render_summary(stats_map: &BTreeMap<String, DockerStats>, sys: &System) {
    let global_cpu = sys.global_cpu_usage() as f64;
    let total_mem = sys.total_memory();
    let used_mem = sys.used_memory();
    let free_mem = sys.free_memory();
    let total_swap = sys.total_swap();
    let used_swap = sys.used_swap();
    let cpu_count = sys.cpus().len();

    // Calculate total Docker stats
    let mut docker_total_cpu = 0.0;
    let mut docker_total_mem_bytes = 0.0;

    for stats in stats_map.values() {
        docker_total_cpu += parse_perc(&stats.cpu_perc);
        let (usage_str, _) = split_val(&stats.mem_usage);
        docker_total_mem_bytes += parse_bytes(usage_str);
    }

    let docker_mem_perc = if total_mem > 0 {
        (docker_total_mem_bytes / total_mem as f64) * 100.0
    } else {
        0.0
    };

    let docker_cpu_relative = if cpu_count > 0 {
        docker_total_cpu / cpu_count as f64
    } else {
        0.0
    };

    println!("{}", "SYSTEM RESOURCES".bold().underline());

    let mut table = Table::new();
    table
        .load_preset(NOTHING)
        .set_content_arrangement(ContentArrangement::Dynamic);

    // Fixed widths for alignment
    let usage_w = 10;
    let total_w = 10;

    // Row 1: System CPU
    table.add_row(vec![
        Cell::new("System CPU:").add_attribute(Attribute::Bold),
        Cell::new(format!("{:.1}%", global_cpu)).set_alignment(CellAlignment::Right),
        Cell::new(render_bar_only(global_cpu, 30)).fg(get_color_for_perc(global_cpu)),
        Cell::new(format!("({} cores)", cpu_count)),
    ]);

    // Row 2: Docker CPU
    table.add_row(vec![
        Cell::new("Docker CPU:").add_attribute(Attribute::Bold),
        Cell::new(format!("{:.1}%", docker_cpu_relative)).set_alignment(CellAlignment::Right),
        Cell::new(render_bar_only(docker_cpu_relative, 30))
            .fg(get_color_for_perc(docker_cpu_relative)),
        Cell::new(format!("({:.1}% aggregate)", docker_total_cpu)),
    ]);

    // Row 3: System Memory
    let mem_perc = (used_mem as f64 / total_mem as f64) * 100.0;
    let sys_mem_info = format!(
        "{:>usage_w$} / {:<total_w$} ({} free)",
        format_bytes(used_mem as f64),
        format_bytes(total_mem as f64),
        format_bytes(free_mem as f64),
        usage_w = usage_w,
        total_w = total_w
    );

    table.add_row(vec![
        Cell::new("System Mem:").add_attribute(Attribute::Bold),
        Cell::new(format!("{:.1}%", mem_perc)).set_alignment(CellAlignment::Right),
        Cell::new(render_bar_only(mem_perc, 30)).fg(get_color_for_perc(mem_perc)),
        Cell::new(sys_mem_info),
    ]);

    // Row 4: Docker Memory
    let docker_mem_info = format!(
        "{:>usage_w$} / {:<total_w$}",
        format_bytes(docker_total_mem_bytes),
        format_bytes(total_mem as f64),
        usage_w = usage_w,
        total_w = total_w
    );

    table.add_row(vec![
        Cell::new("Docker Mem:").add_attribute(Attribute::Bold),
        Cell::new(format!("{:.1}%", docker_mem_perc)).set_alignment(CellAlignment::Right),
        Cell::new(render_bar_only(docker_mem_perc, 30)).fg(get_color_for_perc(docker_mem_perc)),
        Cell::new(docker_mem_info),
    ]);

    // Row 5: Swap
    let swap_perc = if total_swap > 0 {
        (used_swap as f64 / total_swap as f64) * 100.0
    } else {
        0.0
    };
    let swap_info = format!(
        "{:>usage_w$} / {:<total_w$}",
        format_bytes(used_swap as f64),
        format_bytes(total_swap as f64),
        usage_w = usage_w,
        total_w = total_w
    );

    table.add_row(vec![
        Cell::new("Swap:").add_attribute(Attribute::Bold),
        Cell::new(format!("{:.1}%", swap_perc)).set_alignment(CellAlignment::Right),
        Cell::new(render_bar_only(swap_perc, 30)).fg(get_color_for_perc(swap_perc)),
        Cell::new(swap_info),
    ]);

    println!("{}", table);
}

fn render_table(stats_map: &BTreeMap<String, DockerStats>) {
    let mut table = Table::new();
    table
        .load_preset(NOTHING)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(vec![
            Cell::new("CONTAINER ID").add_attribute(Attribute::Bold),
            Cell::new("NAME").add_attribute(Attribute::Bold),
            Cell::new("CPU %").add_attribute(Attribute::Bold),
            Cell::new("MEM USAGE / LIMIT").add_attribute(Attribute::Bold),
            Cell::new("MEM %").add_attribute(Attribute::Bold),
            Cell::new("NET I/O").add_attribute(Attribute::Bold),
            Cell::new("BLOCK I/O").add_attribute(Attribute::Bold),
            Cell::new("PIDS").add_attribute(Attribute::Bold),
        ]);

    table.set_constraints(vec![
        ColumnConstraint::ContentWidth,
        ColumnConstraint::UpperBoundary(Width::Fixed(30)),
        ColumnConstraint::ContentWidth,
        ColumnConstraint::ContentWidth,
        ColumnConstraint::ContentWidth,
        ColumnConstraint::ContentWidth,
        ColumnConstraint::ContentWidth,
        ColumnConstraint::ContentWidth,
    ]);

    for i in 0..8 {
        let col = table.column_mut(i).unwrap();
        col.set_cell_alignment(CellAlignment::Left);
        col.set_padding((0, 2));
    }

    let mut max_mem_usage_len = 0;
    let mut max_mem_limit_len = 0;
    let mut max_net_in_len = 0;
    let mut max_net_out_len = 0;
    let mut max_block_in_len = 0;
    let mut max_block_out_len = 0;

    for stats in stats_map.values() {
        let (mem_u, mem_l) = split_val(&stats.mem_usage);
        max_mem_usage_len = max_mem_usage_len.max(mem_u.len());
        max_mem_limit_len = max_mem_limit_len.max(mem_l.len());

        let (net_i, net_o) = split_val(&stats.net_io);
        max_net_in_len = max_net_in_len.max(net_i.len());
        max_net_out_len = max_net_out_len.max(net_o.len());

        let (blk_i, blk_o) = split_val(&stats.block_io);
        max_block_in_len = max_block_in_len.max(blk_i.len());
        max_block_out_len = max_block_out_len.max(blk_o.len());
    }

    for stats in stats_map.values() {
        let cpu_p = parse_perc(&stats.cpu_perc);
        let mem_p = parse_perc(&stats.mem_perc);

        let cpu_color = get_color_for_perc(cpu_p);
        let mem_color = get_color_for_perc(mem_p);

        let (mem_u, mem_l) = split_val(&stats.mem_usage);
        let padded_mem = format!(
            "{:>u_len$} / {:<l_len$}",
            mem_u,
            mem_l,
            u_len = max_mem_usage_len,
            l_len = max_mem_limit_len
        );

        let (net_i, net_o) = split_val(&stats.net_io);
        let padded_net = format!(
            "{:>u_len$} / {:<l_len$}",
            net_i,
            net_o,
            u_len = max_net_in_len,
            l_len = max_net_out_len
        );

        let (blk_i, blk_o) = split_val(&stats.block_io);
        let padded_blk = format!(
            "{:>u_len$} / {:<l_len$}",
            blk_i,
            blk_o,
            u_len = max_block_in_len,
            l_len = max_block_out_len
        );

        table.add_row(vec![
            Cell::new(&stats.id).fg(Color::Grey),
            Cell::new(&stats.name).fg(Color::Cyan),
            Cell::new(render_bar_with_label(cpu_p, &stats.cpu_perc, 8, 12)).fg(cpu_color),
            Cell::new(padded_mem),
            Cell::new(render_bar_with_label(mem_p, &stats.mem_perc, 8, 12)).fg(mem_color),
            Cell::new(padded_net),
            Cell::new(padded_blk),
            Cell::new(&stats.pids),
        ]);
    }

    println!("{}", table);
}

fn split_val(val: &str) -> (&str, &str) {
    let mut parts = val.splitn(2, " / ");
    let first = parts.next().unwrap_or("");
    let second = parts.next().unwrap_or("");
    (first, second)
}

fn parse_perc(perc_str: &str) -> f64 {
    perc_str.trim_end_matches('%').parse::<f64>().unwrap_or(0.0)
}

fn parse_bytes(s: &str) -> f64 {
    let s = s.trim();
    let mut num_part = String::new();
    let mut unit_part = String::new();

    for c in s.chars() {
        if c.is_digit(10) || c == '.' {
            num_part.push(c);
        } else {
            unit_part.push(c);
        }
    }

    let num = num_part.parse::<f64>().unwrap_or(0.0);
    let unit = unit_part.trim().to_lowercase();

    match unit.as_str() {
        "k" | "kb" | "kib" => num * 1024.0,
        "m" | "mb" | "mib" => num * 1024.0 * 1024.0,
        "g" | "gb" | "gib" => num * 1024.0 * 1024.0 * 1024.0,
        "t" | "tb" | "tib" => num * 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => num,
    }
}

fn format_bytes(bytes: f64) -> String {
    if bytes >= 1024.0 * 1024.0 * 1024.0 * 1024.0 {
        format!("{:.2}TiB", bytes / (1024.0 * 1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.2}GiB", bytes / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024.0 * 1024.0 {
        format!("{:.2}MiB", bytes / (1024.0 * 1024.0))
    } else if bytes >= 1024.0 {
        format!("{:.2}KiB", bytes / 1024.0)
    } else {
        format!("{:.0}B", bytes)
    }
}

fn get_color_for_perc(perc: f64) -> Color {
    if perc > 80.0 {
        Color::Red
    } else if perc > 50.0 {
        Color::Yellow
    } else {
        Color::Green
    }
}

fn render_bar_only(percentage: f64, width: usize) -> String {
    let filled_len = ((percentage.min(100.0) / 100.0) * width as f64).round() as usize;
    let filled_len = filled_len.min(width);

    let mut bar = String::new();
    for i in 0..width {
        if i < filled_len {
            bar.push('█');
        } else {
            bar.push('░');
        }
    }
    format!("[{}]", bar)
}

fn render_bar_with_label(
    percentage: f64,
    label: &str,
    label_width: usize,
    bar_width: usize,
) -> String {
    let bar = render_bar_only(percentage, bar_width);
    format!("{:<label_width$} {}", label, bar, label_width = label_width)
}
