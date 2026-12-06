//! Lightweight CUDA device metadata. Never imports a model or Python runtime.
use crate::system::DesktopCommandExt;
use serde_json::{json, Value};
use std::{
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

static CUDA: Mutex<Option<(Instant, Vec<Value>)>> = Mutex::new(None);

fn parse_cuda(text: &str) -> Option<Value> {
    // CUDA currently uses its default device; do not expose unsupported CUDA indices.
    for line in text.lines() {
        let fields: Vec<_> = line.rsplitn(3, ',').map(str::trim).collect();
        if fields.len() != 3 {
            continue;
        }
        let (Ok(free), Ok(total)) = (fields[0].parse::<u64>(), fields[1].parse::<u64>()) else {
            continue;
        };
        let name = fields[2].trim_matches('"');
        if name.is_empty() || total == 0 {
            continue;
        }
        return Some(
            json!({"id":"cuda","name":format!("{name} ({total} MiB, {free} MiB free)"),"backend":"CUDA"}),
        );
    }
    None
}

pub fn cuda_devices() -> Vec<Value> {
    if let Ok(cache) = CUDA.lock() {
        if let Some((at, values)) = cache.as_ref() {
            if at.elapsed() < Duration::from_secs(300) {
                return values.clone();
            }
        }
    }
    let mut gpu = json!({"id":"cuda","name":"NVIDIA · CUDA","backend":"CUDA"});
    if let Ok(mut child) = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total,memory.free",
            "--format=csv,noheader,nounits",
        ])
        .background()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        let until = Instant::now() + Duration::from_secs(3);
        loop {
            if child.try_wait().ok().flatten().is_some() {
                if let Ok(out) = child.wait_with_output() {
                    if out.status.success() {
                        if let Some(device) = parse_cuda(&String::from_utf8_lossy(&out.stdout)) {
                            gpu = device;
                        }
                    }
                }
                break;
            }
            if Instant::now() >= until {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let values = vec![json!({"id":"cpu","name":"CPU"}), gpu];
    if let Ok(mut cache) = CUDA.lock() {
        *cache = Some((Instant::now(), values.clone()));
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cuda_metadata_uses_the_same_name_and_memory_format_as_vulkan() {
        let gpu = parse_cuda(
            "NVIDIA GeForce RTX 4060 Laptop GPU, 8188, 7181\nNVIDIA Other GPU, 4096, 2000",
        )
        .unwrap();
        assert_eq!(gpu["id"], "cuda");
        assert_eq!(
            gpu["name"],
            "NVIDIA GeForce RTX 4060 Laptop GPU (8188 MiB, 7181 MiB free)"
        );
        assert_eq!(gpu["backend"], "CUDA");
        assert!(parse_cuda("NVIDIA GPU, N/A, N/A").is_none());
        assert!(parse_cuda("invalid").is_none());
        assert!(parse_cuda("GPU, 0, 0").is_none());
    }
}
