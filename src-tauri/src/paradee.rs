use anyhow::{anyhow, Context, Result};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

const WORKER: &str = r#"
import sys, wave, array, math
from paradee import Paradee, SAMPLE_RATE
text, voice, speed, output = sys.argv[1:]
if voice not in ('bf_isabella', 'af_heart', 'am_puck', 'bm_fable'):
    raise ValueError('Nieobsługiwany głos Paradee')
audio = Paradee(version='1.2')(text, voice=voice, speed=float(speed))
samples = audio.tolist() if hasattr(audio, 'tolist') else list(audio)
if len(samples) == 0 or not all(math.isfinite(float(sample)) for sample in samples):
    raise ValueError('Paradee nie wygenerował poprawnego dźwięku')
pcm = array.array('h', (int(max(-1.0, min(1.0, float(sample))) * 32767) for sample in samples))
if sys.byteorder != 'little':
    pcm.byteswap()
with wave.open(output, 'wb') as wav:
    wav.setnchannels(1); wav.setsampwidth(2); wav.setframerate(SAMPLE_RATE)
    wav.writeframes(pcm.tobytes())
"#;

pub async fn synthesize(text: String, voice: String, speed: f32, output: &Path) -> Result<Vec<u8>> {
    let output = output.to_path_buf();
    tokio::task::spawn_blocking(move || {
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent).context("Nie można utworzyć katalogu tymczasowego")?;
        }
        if text.trim().is_empty() {
            return Err(anyhow!("Wklej tekst do przeczytania."));
        }
        if !matches!(voice.as_str(), "bf_isabella" | "af_heart" | "am_puck" | "bm_fable") {
            return Err(anyhow!("Nieobsługiwany głos Paradee: {voice}"));
        }
        let python = resolve_python()?;
        let result = Command::new(&python)
            .arg("-c").arg(WORKER)
            .arg(&text).arg(&voice).arg(speed.clamp(0.5, 2.0).to_string()).arg(&output)
            .output()
            .context("Nie udało się uruchomić Pythona. Ustaw TTSHUB_PYTHON lub dodaj python do PATH.")?;
        if !result.status.success() {
            let details = String::from_utf8_lossy(&result.stderr);
            return Err(anyhow!("Paradee nie wystartował. Sprawdź, czy używany Python ma pakiet paradee.\n{details}"));
        }
        std::fs::read(&output).with_context(|| format!("Nie można odczytać WAV Paradee: {}", output.display()))
    })
    .await
    .context("Przerwano zadanie Paradee")?
}

fn resolve_python() -> Result<PathBuf> {
    let mut candidates = Vec::<OsString>::new();
    if let Some(configured) = std::env::var_os("TTSHUB_PYTHON") {
        candidates.push(configured);
    }
    if let Some(path) = std::env::var_os("PATH") {
        candidates.extend(
            std::env::split_paths(&path)
                .map(|directory| directory.join("python.exe").into_os_string()),
        );
    }
    candidates.push(OsString::from("python"));

    let mut errors = Vec::new();
    for candidate in candidates {
        match Command::new(&candidate)
            .args(["-c", "from paradee import Paradee, SAMPLE_RATE"])
            .output()
        {
            Ok(result) if result.status.success() => return Ok(PathBuf::from(candidate)),
            Ok(result) => {
                let details = String::from_utf8_lossy(&result.stderr).trim().to_string();
                if !details.is_empty() {
                    errors.push(details);
                }
            }
            Err(error) => errors.push(error.to_string()),
        }
    }

    let details = errors
        .last()
        .map(|error| format!(" Ostatni błąd: {error}"))
        .unwrap_or_default();
    Err(anyhow!(
        "Nie znaleziono Pythona z działającym pakietem Paradee. Ustaw TTSHUB_PYTHON na interpreter, który uruchamia Paradee.{details}"
    ))
}
