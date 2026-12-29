//! Speech to text with Whisper, an open model that runs on this computer. Its files are packed beside the program.
//! It works in a process of its own, so the memory is free again afterwards and a fault cannot take the window along.
//! Anybody who wants another program names it in settings.json: {"speech": ["program", "{file}", "{language}"]}.
use crate::{commands, window};
use paperthread_core::engine::{Settings, find_program};
use paperthread_core::{Error, Result, refuse, store};
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperVadContext, WhisperVadContextParams,
    WhisperVadParams,
};

/// The words in a recording that came from the page. The recording is not kept.
pub fn write_down(library: &Path, sound: &[u8], language: &str) -> Result<String> {
    let command = command(library)?;
    let folder = dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("paperthread");
    store::make_folder(&folder)?;
    let file = folder.join(format!("speech-{}-{}.wav", std::process::id(), store::seconds()));
    store::write(&file, sound)?;
    let filled = command.iter().map(|a| a.replace("{file}", &file.to_string_lossy()).replace("{language}", language));
    let filled: Vec<String> = filled.collect();
    let done = Command::new(&filled[0]).args(&filled[1..]).stdin(Stdio::null()).output();
    let _ = std::fs::remove_file(&file);
    let done = done.map_err(Error::file(Path::new(&filled[0])))?;
    if done.status.success() {
        Ok(String::from_utf8_lossy(&done.stdout).trim().to_owned())
    } else {
        refuse(format!("The recording could not be written down. {}", String::from_utf8_lossy(&done.stderr).trim()))
    }
}

fn command(library: &Path) -> Result<Vec<String>> {
    let mut chosen = Settings::load(library)?.speech;
    let Some(first) = chosen.first_mut() else {
        let program = commands::program().to_string_lossy().into_owned();
        return Ok(vec![program, "hear".into(), "{file}".into(), "{language}".into()]);
    };
    let Some(found) = find_program(first) else {
        return refuse(format!("{first}, which writes down speech, is not installed"));
    };
    *first = found.to_string_lossy().into_owned();
    Ok(chosen)
}

/// The words in a recording with 16000 samples a second on one channel. Empty when nobody speaks in it.
pub fn hear(file: &Path, language: &str) -> Result<String> {
    whisper_rs::install_logging_hooks(); // the engine's own messages would end up among the words
    let sound = samples(file)?;
    if !somebody_speaks(&sound)? {
        return Ok(String::new()); // Whisper would make up words, such as "Thank you."
    }
    let mut how = WhisperContextParameters::new();
    how.use_gpu(true).flash_attn(true);
    let whisper = WhisperContext::new_with_params(model("whisper.bin")?, how).or_else(no("start"))?;
    let mut state = whisper.create_state().or_else(no("start"))?;
    let mut order = FullParams::new(SamplingStrategy::BeamSearch { beam_size: 5, patience: -1.0 });
    let short = language.split('-').next().unwrap_or_default().to_lowercase();
    order.set_language(Some(if whisper_rs::get_lang_id(&short).is_some() { &short } else { "auto" }));
    order.set_print_progress(false);
    // Time marks stay on although nobody sees them: without them Whisper repeated one sentence over and over.
    state.full(order, &sound).or_else(no("listen"))?;
    let words = state.as_iter().map(|part| part.to_str_lossy().map(|t| t.into_owned()).or_else(no("read its words")));
    Ok(words.collect::<Result<String>>()?.trim().to_owned())
}

fn samples(file: &Path) -> Result<Vec<f32>> {
    let mut sound = hound::WavReader::open(file).or_else(no("read the recording"))?;
    let kind = sound.spec();
    if (kind.channels, kind.sample_rate, kind.bits_per_sample) != (1, 16000, 16) {
        return refuse("The recording needs one channel with 16000 samples of 16 bits a second");
    }
    sound.samples::<i16>().map(|s| s.map(|s| f32::from(s) / 32768.0).or_else(no("read the recording"))).collect()
}

fn somebody_speaks(sound: &[f32]) -> Result<bool> {
    if sound.is_empty() {
        return Ok(false);
    }
    let file = model("silence.bin")?;
    let mut ear =
        WhisperVadContext::new(&file.to_string_lossy(), WhisperVadContextParams::new()).or_else(no("start"))?;
    let speech = ear.segments_from_samples(WhisperVadParams::new(), sound).or_else(no("listen"))?;
    Ok(speech.num_segments() > 0)
}

fn model(name: &str) -> Result<PathBuf> {
    let file = window::resources()?.join("whisper").join(name);
    if file.is_file() { Ok(file) } else { refuse(format!("The speech model is missing: {}", file.display())) }
}

fn no<T, E: Display>(what: &str) -> impl Fn(E) -> Result<T> {
    move |problem| refuse(format!("The speech model could not {what}: {problem}"))
}
