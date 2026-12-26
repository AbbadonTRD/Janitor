//! The way to a service and back. Written after the documents of the three in December 2026:
//! https://platform.claude.com/docs/en/build-with-claude/structured-outputs
//! https://developers.openai.com/api/docs/guides/structured-outputs
//! https://docs.ollama.com/api/chat

use crate::key::Key;
use crate::{answer, question, Explained, Question, Service, Trouble};
use janitor_core::http;
use serde_json::{json, Value};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use windows::core::HRESULT;
use windows::Win32::Networking::WinHttp::ERROR_WINHTTP_INVALID_SERVER_RESPONSE;

/// The cheapest of each service, a tenth of a dollar for a million words in. Enough for two sentences.
/// https://platform.claude.com/docs/en/models/overview
const CLAUDE: &str = "claude-haiku-5-5";
/// https://developers.openai.com/api/docs/models
const CHAT_GPT: &str = "gpt-6-luna";

const LIMIT: Duration = Duration::from_secs(60);
/// Without a strong graphics card a model on this PC needs that long, the first time it is also loaded.
const LIMIT_HERE: Duration = Duration::from_secs(300);

/// Where a service is, and how long it may take. Only the tests set another address or time.
#[derive(Debug)]
pub struct Line {
    pub service: Service,
    pub base: String,
    pub key: Option<Key>,
    pub limit: Duration,
}

impl Line {
    pub fn new(service: Service, key: Option<Key>) -> Self {
        let base = match service {
            // By number: the name could lead to another program on this PC.
            Service::Ollama => "http://127.0.0.1:11434",
            Service::Claude => "https://api.anthropic.com",
            Service::ChatGpt => "https://api.openai.com",
        };
        let limit = if service == Service::Ollama { LIMIT_HERE } else { LIMIT };
        Self { service, base: base.into(), key, limit }
    }

    pub fn ask(&self, model: Option<&str>, question: &Question, account: &[String]) -> Result<Vec<Explained>, Trouble> {
        if self.key.is_none() && self.service != Service::Ollama {
            return Err(Trouble::NoKey);
        }
        let until = Instant::now() + self.limit;
        let model = match self.service {
            Service::Ollama => {
                let mut all = self.installed(until)?.into_iter();
                match model {
                    Some(model) => all.find(|m| m == model),
                    None => all.next(),
                }
                .ok_or(Trouble::NoModel)?
            }
            Service::Claude => model.unwrap_or(CLAUDE).into(),
            Service::ChatGpt => model.unwrap_or(CHAT_GPT).into(),
        };
        let rules = question::rules(question.language);
        let finds = question::payload(question, account).to_string();
        let (path, body) = self.body(&model, &rules, &finds, question.finds.len());
        let reply = self.request(path, Some(&body), until)?;
        answer::read(self.text(&reply).ok_or(Trouble::Answer)?, question)
    }

    pub fn models(&self) -> Result<Vec<String>, Trouble> {
        self.installed(Instant::now() + self.limit)
    }

    /// Only those that run on this PC and can write.
    fn installed(&self, until: Instant) -> Result<Vec<String>, Trouble> {
        let reply = self.request("/api/tags", None, until)?;
        let models = reply["models"].as_array().ok_or(Trouble::Answer)?;
        let here = |m: &&Value| {
            // Those in the cloud of Ollama would send everything to the internet.
            let away = m.get("remote_host").is_some_and(|h| h.as_str().is_some_and(|h| !h.is_empty()));
            let writes = m["capabilities"].as_array().is_none_or(|all| all.iter().any(|c| c == "completion"));
            !away && writes
        };
        let names = models.iter().filter(here).filter_map(|m| m["name"].as_str());
        Ok(names.filter(|n| !n.ends_with("-cloud") && !n.ends_with(":cloud")).map(String::from).collect())
    }

    /// All three can be held to this form, so the answer needs no guessing.
    fn body(&self, model: &str, rules: &str, finds: &str, count: usize) -> (&'static str, Value) {
        let form = json!({
            "type": "object",
            "properties": { "finds": { "type": "array", "items": {
                "type": "object",
                "properties": { "id": { "type": "integer" }, "text": { "type": "string" } },
                "required": ["id", "text"],
                "additionalProperties": false,
            } } },
            "required": ["finds"],
            "additionalProperties": false,
        });
        let user = json!({ "role": "user", "content": finds });
        // Two sentences each, and for the two that think first some room for that.
        let answer = (200 * count).min(30_000);
        let with_thinking = answer + 8_000;
        match self.service {
            Service::Ollama => {
                // Without it Ollama leaves out what does not fit, and says nothing. Two letters for a token is little,
                // but names of files are no words.
                let room = ((rules.len() + finds.len()) / 2 + answer + 500).next_multiple_of(4096).min(65_536);
                let body = json!({
                    "model": model,
                    "messages": [{ "role": "system", "content": rules }, user],
                    "format": form,
                    "stream": false,
                    "think": false,
                    "options": { "temperature": 0, "num_ctx": room, "num_predict": answer + 200 },
                });
                ("/api/chat", body)
            }
            Service::Claude => {
                let body = json!({
                    "model": model,
                    "max_tokens": with_thinking,
                    "system": rules,
                    "messages": [user],
                    "output_config": { "effort": "low", "format": { "type": "json_schema", "schema": form } },
                });
                ("/v1/messages", body)
            }
            Service::ChatGpt => {
                let body = json!({
                    "model": model,
                    "instructions": rules,
                    "input": finds,
                    "max_output_tokens": with_thinking,
                    "reasoning": { "effort": "low" },
                    // Otherwise OpenAI keeps the question.
                    "store": false,
                    "text": { "format": { "type": "json_schema", "name": "finds", "strict": true, "schema": form } },
                });
                ("/v1/responses", body)
            }
        }
    }

    /// What the model wrote, if it came to its end.
    fn text<'a>(&self, reply: &'a Value) -> Option<&'a str> {
        let is = |value: &Value, what: &str| value.as_str() == Some(what);
        match self.service {
            Service::Ollama => is(&reply["done_reason"], "stop").then_some(&reply["message"]["content"])?.as_str(),
            Service::Claude => {
                let blocks = reply["content"].as_array().filter(|_| is(&reply["stop_reason"], "end_turn"))?;
                blocks.iter().rfind(|b| is(&b["type"], "text"))?["text"].as_str()
            }
            Service::ChatGpt => {
                let output = reply["output"].as_array().filter(|_| is(&reply["status"], "completed"))?;
                let parts = output.iter().filter(|o| is(&o["type"], "message")).filter_map(|o| o["content"].as_array());
                parts.flatten().find(|p| is(&p["type"], "output_text"))?["text"].as_str()
            }
        }
    }

    fn headers(&self) -> Vec<(&'static str, String)> {
        let key = self.key.as_ref().map(Key::text).unwrap_or_default();
        match self.service {
            // With a header no answer can lead the request on to another address.
            Service::Ollama => vec![("Accept", "application/json".into())],
            Service::Claude => vec![("x-api-key", key.into()), ("anthropic-version", "2026-10-21".into())],
            Service::ChatGpt => vec![("Authorization", format!("Bearer {key}"))],
        }
    }

    fn request(&self, path: &str, body: Option<&Value>, until: Instant) -> Result<Value, Trouble> {
        let left = until.saturating_duration_since(Instant::now());
        let (url, headers) = (format!("{}{path}", self.base), self.headers());
        let body = body.map(|b| b.to_string().into_bytes());
        // The request only limits every single step, so the whole of it is waited for here. It gets a bit more time,
        // that way a step can only run out in there before the service was even reached.
        let seconds = left.as_secs() as i32 + 5;
        let (tell, told) = mpsc::channel();
        std::thread::spawn(move || {
            let headers: Vec<_> = headers.iter().map(|(name, value)| (*name, value.as_str())).collect();
            tell.send(http::request(&url, &headers, body.as_deref(), seconds))
        });
        let answer = told.recv_timeout(left).map_err(|_| Trouble::Time)?.map_err(|e| self.unreachable(&e))?;
        if answer.status != 200 {
            return Err(self.refused(answer.status, &answer.body));
        }
        serde_json::from_slice(&answer.body).map_err(|_| Trouble::Answer)
    }

    fn unreachable(&self, error: &http::Error) -> Trouble {
        let nonsense = HRESULT::from_win32(ERROR_WINHTTP_INVALID_SERVER_RESPONSE);
        match error {
            http::Error::Address | http::Error::TooLarge | http::Error::Stopped => Trouble::Answer,
            http::Error::Windows(e) if e.code() == nonsense => Trouble::Answer,
            http::Error::Windows(_) if self.service == Service::Ollama => Trouble::NotRunning,
            http::Error::Windows(_) => Trouble::Offline,
        }
    }

    fn refused(&self, status: u32, body: &[u8]) -> Trouble {
        let body: Value = serde_json::from_slice(body).unwrap_or_default();
        let error = &body["error"];
        let own = self.service == Service::Ollama;
        match status {
            402 => Trouble::NoCredit,
            400 | 429 if is_spent(error) => Trouble::NoCredit,
            401 | 403 if !own => Trouble::WrongKey,
            404 if own => Trouble::NoModel,
            429 | 500.. => Trouble::Busy,
            _ => Trouble::Answer,
        }
    }
}

/// Whether the money is the reason. Both say it with the status of something else.
/// https://platform.claude.com/docs/en/api/errors
/// https://developers.openai.com/api/docs/guides/error-codes
fn is_spent(error: &Value) -> bool {
    const CODES: [&str; 7] = [
        "enforced_spend_limit_reached",
        "insufficient_quota",
        "credit_balance_exhausted",
        "organization_spend_limit_exceeded",
        "project_spend_limit_exceeded",
        "api_key_spend_limit_exceeded",
        "organization_usage_limit_exceeded",
    ];
    // For these Claude has no code, only a sentence.
    const SENTENCES: [&str; 2] = ["credit balance is too low", "API usage limits"];
    let codes = [&error["type"], &error["code"], &error["details"]["error_code"]];
    codes.into_iter().filter_map(Value::as_str).any(|c| CODES.contains(&c))
        || error["message"].as_str().is_some_and(|m| SENTENCES.iter().any(|s| m.contains(s)))
}
