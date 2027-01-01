//! Maps documented ConversationRelay messages to internal events. Exercised with synthetic JSON only.
//! https://www.twilio.com/docs/voice/conversationrelay/websocket-messages, checked 2027-01-01.
use super::Event;
use serde_json::Value;

/// Twilio prompts carry no sequence number, so utterances are numbered here on arrival.
/// A duplicate sent by the network would therefore look like new speech.
#[derive(Default)]
pub struct Inbound {
    finished: u64,
}
impl Inbound {
    /// Caller metadata such as numbers, names and custom parameters is never read.
    /// Unknown messages, including silence and playback markers, have no mapping yet.
    pub fn event(&mut self, message: &Value) -> Option<Event> {
        match message["type"].as_str()? {
            "setup" => Some(Event::Started),
            "interrupt" => Some(Event::Interrupted),
            "error" => Some(Event::Ended),
            "prompt" => {
                let text = message["voicePrompt"].as_str().unwrap_or_default().into();
                let utterance = self.finished + 1;
                match message["last"].as_bool()? {
                    false => Some(Event::Partial { utterance, text }),
                    true => {
                        self.finished = utterance;
                        Some(Event::Final { utterance, text })
                    }
                }
            }
            _ => None,
        }
    }
}
