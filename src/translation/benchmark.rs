use std::error::Error;
use std::path::Path;
use std::time::Instant;

use openvino::{Core, DeviceType, PropertyKey};
use openvino_genai::{Streamer, StreamingStatus};

use super::{Device, compile, cpu_threads, generation_config, load_model, prompt};
use crate::languages::{ENGLISH, GERMAN};

pub fn run(device: Device) -> Result<(), Box<dyn Error>> {
    let model = load_model()?;
    if Path::new("/.flatpak-info").is_file() {
        // Use the official binding's safe loader for the packaged C library.
        openvino_sys::library::load_from("/app/lib/libopenvino_c.so")?;
    }
    let core = Core::new()?;
    let name = core.get_property(&DeviceType::from(device.id()), &PropertyKey::DeviceFullName)?;
    println!("device={} name={name}", device.id());
    if matches!(device, Device::CpuFallback) {
        println!("cpu_thread_limit={}", cpu_threads());
    }

    let started = Instant::now();
    let mut pipeline = compile(model, device)?;
    println!("model_load_ms={}", started.elapsed().as_millis());
    let config = generation_config(&pipeline)?;

    let train = prompt(
        "The next train leaves at 14:35. Please bring two tickets.",
        ENGLISH,
        GERMAN,
    );
    let mut initial = None;
    for (sample, prompt) in [
        ("first", train.clone()),
        (
            "reverse",
            prompt("Der nächste Zug fährt um 14:35 ab.", GERMAN, ENGLISH),
        ),
        ("short", prompt("See you tomorrow.", ENGLISH, GERMAN)),
        ("repeat", train.clone()),
    ] {
        let started = Instant::now();
        let result = pipeline.generate(&prompt, Some(&config), None)?;
        let elapsed = started.elapsed().as_millis();
        let metrics = result.get_perf_metrics()?;
        let output = result.get_string()?;
        println!(
            "{sample} total_ms={elapsed} first_token_ms={:.0} tokens={} tokens_per_second={:.1}",
            metrics.get_ttft()?.0,
            metrics.get_num_generation_tokens()?,
            metrics.get_throughput()?.0,
        );
        println!("{sample} output={output}");

        match sample {
            "first" if output.contains("14:35") && output.contains("Zug") => {
                initial = Some((output, metrics.get_num_generation_tokens()?));
            }
            "reverse"
                if output.contains("14:35") && output.to_ascii_lowercase().contains("train") => {}
            "short" if output.to_ascii_lowercase().contains("morgen") => {}
            "repeat" if initial.as_ref().is_some_and(|(text, _)| text == &output) => {}
            _ => return Err(format!("Unexpected translation for the {sample} fixture").into()),
        }
    }

    let streamer = Streamer::new(|chunk| {
        if chunk.trim().is_empty() {
            StreamingStatus::Running
        } else {
            StreamingStatus::Cancel
        }
    });
    let canceled = pipeline.generate(&train, Some(&config), Some(&streamer))?;
    let canceled_tokens = canceled.get_perf_metrics()?.get_num_generation_tokens()?;
    let (expected, complete_tokens) = initial.ok_or("The first fixture did not complete")?;
    println!("canceled_tokens={canceled_tokens} complete_tokens={complete_tokens}");
    if canceled_tokens >= complete_tokens
        || pipeline
            .generate(&train, Some(&config), None)?
            .get_string()?
            != expected
    {
        return Err("Cancellation or request isolation check failed".into());
    }
    Ok(())
}
