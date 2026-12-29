//! A helper for a model that is only an address. This program keeps the conversation with the model, runs the tools that
//! it asks for, and sends the results back, in the "chat completions" form of OpenAI
//! (https://developers.openai.com/api/reference), which Ollama, LM Studio, OpenRouter and many others answer too.
use crate::desk::Desk;
use crate::keys;
use crate::tools::{self, Output};
use base64::Engine;
use paperthread_core::talk::State;
use paperthread_core::{Error, Result, refuse};
use serde_json::{Value, json};
use std::time::Duration;

/// A model that thinks long, or a slow computer, may need minutes.
const ONE_ANSWER: Duration = Duration::from_secs(900);
/// So often a model may write past the reader before it is given up.
const REMINDERS: usize = 4;
const REMINDER: &str = "The reader cannot see this. They see only what you send with the tool `reply` and the notes that \
                        you save with `add`. Go on with the tools, and use `wait` when you have nothing left to do.";
const NO_EYES: &str = "This model cannot look at pictures. Work with `text` and `find`.";

pub fn talk(desk: &Desk, url: &str, model: &str) -> Result<()> {
    let service = Service { url: url.into(), model: model.into(), key: keys::of(url)?, tools: described(desk) };
    let mut messages = vec![
        json!({"role": "system", "content": desk.guide(None)}),
        json!({"role": "user", "content": "Begin. Use the tools."}),
    ];
    let mut reminders = 0;
    loop {
        let answer = service.ask(&mut messages)?;
        let calls = answer["tool_calls"].as_array().cloned().unwrap_or_default();
        let words = answer["content"].as_str().unwrap_or_default().to_owned();
        let mut said = json!({"role": "assistant", "content": words});
        if !calls.is_empty() {
            said["tool_calls"] = json!(calls);
        }
        messages.push(said);
        if calls.is_empty() {
            if desk.reading.talk().state()? == State::Done {
                say!("{words}");
                return Ok(());
            }
            reminders += 1;
            if reminders > REMINDERS {
                return refuse(format!("{model} does not use its tools, so it cannot help here. It wrote: {words}"));
            }
            messages.push(json!({"role": "user", "content": REMINDER}));
            continue;
        }
        reminders = 0;
        // a picture cannot be the answer of a tool in this form, so it follows as a message
        let mut pictures = Vec::new();
        for call in &calls {
            let name = call["function"]["name"].as_str().unwrap_or_default();
            let text = match run(desk, name, &call["function"]["arguments"]) {
                Ok(Output::Text(text)) if name == "wait" && text.starts_with("STOP") => return Ok(()),
                Ok(Output::Text(text)) => text,
                Ok(Output::Picture(file)) => {
                    let bytes = std::fs::read(&file).map_err(Error::file(&file))?;
                    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
                    pictures.push(json!({"type": "image_url",
                        "image_url": {"url": format!("data:image/png;base64,{data}")}}));
                    "The picture follows.".into()
                }
                Err(problem) => format!("REFUSED: {problem}"),
            };
            messages.push(json!({"role": "tool", "tool_call_id": call["id"], "content": text}));
        }
        if !pictures.is_empty() {
            messages.push(json!({"role": "user", "content": pictures}));
        }
    }
}

fn run(desk: &Desk, name: &str, arguments: &Value) -> Result<Output> {
    // the form says that this is text with JSON in it, and some services send the JSON itself
    let arguments = match arguments.as_str() {
        Some(text) if text.trim().is_empty() => json!({}),
        Some(text) => serde_json::from_str(text).or_else(|e| refuse(format!("The JSON could not be read: {e}")))?,
        None => arguments.clone(),
    };
    tools::run(desk, name, &arguments, None)
}

fn described(desk: &Desk) -> Value {
    tools::all(desk.reading.info.shelf)
        .into_iter()
        .filter(|t| t.name != "guide") // it is the first message
        .map(|t| {
            json!({"type": "function",
                   "function": {"name": t.name, "description": t.about, "parameters": t.arguments}})
        })
        .collect()
}

struct Service {
    url: String,
    model: String,
    key: Option<String>,
    tools: Value,
}

enum Failure {
    /// Worth another try.
    Busy(String),
    Refused(u16, String),
}

impl Service {
    /// The next message of the model.
    fn ask(&self, messages: &mut [Value]) -> Result<Value> {
        let mut pause = 5;
        loop {
            match self.send(messages) {
                Ok(message) => return Ok(message),
                Err(Failure::Refused(400..=422, _)) if take_pictures_out(messages) => {}
                Err(Failure::Busy(_)) if pause <= 80 => {
                    std::thread::sleep(Duration::from_secs(pause));
                    pause *= 2;
                }
                Err(Failure::Busy(problem) | Failure::Refused(_, problem)) => {
                    return refuse(format!("{} did not answer: {problem}", self.url));
                }
            }
        }
    }

    fn send(&self, messages: &[Value]) -> std::result::Result<Value, Failure> {
        let mut request = ureq::post(format!("{}/chat/completions", self.url))
            .config()
            .http_status_as_error(false)
            .timeout_global(Some(ONE_ANSWER))
            .build();
        if let Some(key) = &self.key {
            request = request.header("authorization", format!("Bearer {key}"));
        }
        let mut answer = request
            .send_json(json!({"model": self.model, "messages": messages, "tools": self.tools}))
            .map_err(|e| Failure::Refused(0, e.to_string()))?;
        let status = answer.status().as_u16();
        let text = answer.body_mut().read_to_string().map_err(|e| Failure::Busy(e.to_string()))?;
        let body: Value = serde_json::from_str(&text).unwrap_or_default();
        if status == 200 && body["choices"][0]["message"].is_object() {
            return Ok(body["choices"][0]["message"].clone());
        }
        let problem = body["error"]["message"].as_str().or(body["error"].as_str()).unwrap_or(&text);
        let problem = format!("{} ({status})", problem.chars().take(500).collect::<String>());
        Err(if status == 429 || status >= 500 { Failure::Busy(problem) } else { Failure::Refused(status, problem) })
    }
}

/// For a model without eyes. False when there was no picture.
fn take_pictures_out(messages: &mut [Value]) -> bool {
    let mut found = false;
    for message in messages.iter_mut().filter(|m| m["content"].is_array()) {
        message["content"] = json!(NO_EYES);
        found = true;
    }
    found
}
