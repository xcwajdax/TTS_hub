use anyhow::{anyhow, Context, Result};
use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, RwLock};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, Message},
};

const API_BASE: &str = "https://api.elevenlabs.io";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElevenLabsVoice {
    pub voice_id: String,
    pub name: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub labels: serde_json::Value,
    #[serde(default)]
    pub preview_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElevenLabsModel {
    pub model_id: String,
    pub name: String,
    #[serde(default)]
    pub languages: Vec<serde_json::Value>,
    #[serde(default)]
    pub can_do_text_to_speech: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ElevenLabsSynthesisOptions {
    pub stability: f32,
    pub similarity_boost: f32,
    pub style: f32,
    pub speed: f32,
    pub use_speaker_boost: bool,
}

impl Default for ElevenLabsSynthesisOptions {
    fn default() -> Self {
        Self {
            stability: 0.5,
            similarity_boost: 0.75,
            style: 0.0,
            speed: 1.0,
            use_speaker_boost: true,
        }
    }
}

impl ElevenLabsSynthesisOptions {
    pub fn normalize(&mut self) {
        self.stability = self.stability.clamp(0.0, 1.0);
        self.similarity_boost = self.similarity_boost.clamp(0.0, 1.0);
        self.style = self.style.clamp(0.0, 1.0);
        self.speed = self.speed.clamp(0.7, 1.2);
    }
}

#[derive(Debug, Deserialize)]
struct VoicePage {
    #[serde(default)]
    voices: Vec<ElevenLabsVoice>,
    #[serde(default)]
    has_more: bool,
    #[serde(default)]
    next_page_token: Option<String>,
}

pub struct ElevenLabsClient {
    api_key: Arc<RwLock<String>>,
    http: reqwest::Client,
}

impl ElevenLabsClient {
    pub fn new(key: String) -> Self {
        Self {
            api_key: Arc::new(RwLock::new(key)),
            http: reqwest::Client::new(),
        }
    }

    pub fn set_api_key(&self, key: String) {
        if let Ok(mut current) = self.api_key.write() {
            *current = key;
        }
    }

    fn key(&self) -> Result<String> {
        let key = self
            .api_key
            .read()
            .map_err(|e| anyhow!("{e}"))?
            .trim()
            .to_string();
        if key.is_empty() {
            anyhow::bail!("Brak klucza API ElevenLabs");
        }
        Ok(key)
    }

    pub async fn list_models(&self) -> Result<Vec<ElevenLabsModel>> {
        let response = self
            .http
            .get(format!("{API_BASE}/v1/models"))
            .header("xi-api-key", self.key()?)
            .send()
            .await?;
        let response = checked(response).await?;
        let models: Vec<ElevenLabsModel> = response
            .json()
            .await
            .context("Nie można odczytać listy modeli ElevenLabs")?;
        let mut models: Vec<_> = models
            .into_iter()
            .filter(|m| m.can_do_text_to_speech)
            .collect();
        // The API model catalog can lag newly released models or omit models
        // not yet enabled on a particular account. Keep the two current v4
        // model IDs selectable; generation still surfaces account access errors.
        for (model_id, name) in [
            ("eleven_v4", "Eleven v4"),
            ("eleven_v4_turbo", "Eleven v4 Turbo"),
        ] {
            if !models.iter().any(|model| model.model_id == model_id) {
                models.push(ElevenLabsModel {
                    model_id: model_id.to_string(),
                    name: name.to_string(),
                    languages: Vec::new(),
                    can_do_text_to_speech: true,
                });
            }
        }
        Ok(models)
    }

    pub async fn list_voices(&self) -> Result<Vec<ElevenLabsVoice>> {
        let key = self.key()?;
        let mut page_token: Option<String> = None;
        let mut voices = Vec::new();
        for _ in 0..20 {
            let mut request = self
                .http
                .get(format!("{API_BASE}/v2/voices"))
                .header("xi-api-key", key.as_str())
                .query(&[("page_size", "100")]);
            if let Some(token) = page_token.as_deref() {
                request = request.query(&[("next_page_token", token)]);
            }
            let response = checked(request.send().await?).await?;
            let page: VoicePage = response
                .json()
                .await
                .context("Nie można odczytać listy głosów ElevenLabs")?;
            voices.extend(page.voices);
            if !page.has_more {
                break;
            }
            page_token = page.next_page_token;
            if page_token.is_none() {
                break;
            }
        }
        Ok(voices)
    }

    pub async fn probe(&self) -> Result<usize> {
        let voices = self.list_voices().await?;
        Ok(voices.len())
    }

    pub async fn generate(
        &self,
        voice_id: &str,
        model_id: &str,
        text: &str,
        options: Option<ElevenLabsSynthesisOptions>,
    ) -> Result<Vec<u8>> {
        if voice_id.trim().is_empty() {
            anyhow::bail!("Wymagany jest identyfikator głosu ElevenLabs");
        }
        if model_id.trim().is_empty() {
            anyhow::bail!("Wymagany jest model ElevenLabs");
        }
        if !voice_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            anyhow::bail!("Nieprawidłowy identyfikator głosu ElevenLabs");
        }
        if model_id == "eleven_v4_turbo" {
            return self.generate_v4_turbo(voice_id, text, options).await;
        }

        let mut body = serde_json::json!({ "text": text, "model_id": model_id });
        if let Some(mut options) = options {
            options.normalize();
            let mut voice_settings = serde_json::json!({
                "stability": options.stability,
                "similarity_boost": options.similarity_boost,
            });
            // Eleven v4 supports stability and similarity only; the legacy
            // style, speed, and speaker-boost controls are not accepted there.
            if !model_id.starts_with("eleven_v4") {
                voice_settings["style"] = serde_json::json!(options.style);
                voice_settings["speed"] = serde_json::json!(options.speed);
                voice_settings["use_speaker_boost"] = serde_json::json!(options.use_speaker_boost);
            }
            body["voice_settings"] = voice_settings;
        }
        let response = self
            .http
            .post(format!(
                "{API_BASE}/v1/text-to-speech/{voice_id}?output_format=pcm_24000"
            ))
            .header("xi-api-key", self.key()?)
            .json(&body)
            .send()
            .await?;
        let response = checked(response).await?;
        pcm_to_wav(&response.bytes().await?, 24_000)
    }

    async fn generate_v4_turbo(
        &self,
        voice_id: &str,
        text: &str,
        options: Option<ElevenLabsSynthesisOptions>,
    ) -> Result<Vec<u8>> {
        let mut request = format!(
            "wss://api.elevenlabs.io/v1/text-to-dialogue/stream-input?model_id=eleven_v4_turbo&output_format=pcm_24000"
        )
        .into_client_request()?;
        request.headers_mut().insert(
            "xi-api-key",
            self.key()?
                .parse()
                .context("Nieprawidłowy klucz API ElevenLabs")?,
        );
        let (mut socket, _) = connect_async(request)
            .await
            .context("Nie można połączyć z ElevenLabs Text to Dialogue")?;

        let mut register = serde_json::json!({ "voices": [voice_id] });
        if let Some(mut options) = options {
            options.normalize();
            register["voice_settings"] = serde_json::json!({
                "stability": options.stability,
                "similarity_boost": options.similarity_boost,
            });
        }
        socket
            .send(Message::Text(register.to_string().into()))
            .await?;
        socket
            .send(Message::Text(
                serde_json::json!({
                    "inputs": [{ "text": text, "voice_id": voice_id }],
                })
                .to_string()
                .into(),
            ))
            .await?;
        socket
            .send(Message::Text(
                serde_json::json!({ "close_socket": true })
                    .to_string()
                    .into(),
            ))
            .await?;

        let mut pcm = Vec::new();
        while let Some(message) = socket.next().await {
            match message? {
                Message::Text(frame) => {
                    let value: serde_json::Value = serde_json::from_str(&frame)
                        .context("Nie można odczytać odpowiedzi ElevenLabs v4 Turbo")?;
                    if let Some(error) = value.get("error") {
                        anyhow::bail!("ElevenLabs v4 Turbo: {error}");
                    }
                    if let Some(audio) = value.get("audio").and_then(|v| v.as_str()) {
                        pcm.extend(
                            base64::engine::general_purpose::STANDARD
                                .decode(audio)
                                .context("Nieprawidłowy fragment audio ElevenLabs")?,
                        );
                    }
                    if value.get("is_final").and_then(|v| v.as_bool()) == Some(true) {
                        break;
                    }
                }
                Message::Binary(frame) => pcm.extend_from_slice(&frame),
                Message::Close(_) => break,
                _ => {}
            }
        }
        if pcm.is_empty() {
            anyhow::bail!("ElevenLabs v4 Turbo nie zwrócił audio");
        }
        pcm_to_wav(&pcm, 24_000)
    }
}

fn pcm_to_wav(pcm: &[u8], sample_rate: u32) -> Result<Vec<u8>> {
    let data_len = u32::try_from(pcm.len()).context("ElevenLabs audio is too large for WAV")?;
    let riff_len = data_len
        .checked_add(36)
        .context("ElevenLabs audio is too large for WAV")?;
    let mut wav = Vec::with_capacity(pcm.len() + 44);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_len.to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(pcm);
    Ok(wav)
}

async fn checked(response: reqwest::Response) -> Result<reqwest::Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body = response.text().await.unwrap_or_default();
    let detail = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| v.get("detail").cloned())
        .map(|v| v.to_string())
        .unwrap_or(body);
    anyhow::bail!("ElevenLabs API ({status}): {detail}")
}
