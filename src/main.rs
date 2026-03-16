use std::env;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use futures::StreamExt;
use telegram_bot::*;
use rand::seq::SliceRandom;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use std::fs;

struct BotState {
    api: Api,
    active_timers: HashMap<ChatId, JoinHandle<()>>,
    quotes: Vec<String>,
}

#[tokio::main]
async fn main() -> Result<(), anyhow::Error> {
    dotenv::dotenv().ok();
    let token = env::var("TELEGRAM_BOT_TOKEN")
        .expect("TELEGRAM_BOT_TOKEN must be set. Check your .env file.");
    let api = Api::new(token);

    // Load customizable responses
    let quotes_json = fs::read_to_string("quotes.json").expect("Unable to read quotes.json");
    let quotes: Vec<String> = serde_json::from_str(&quotes_json).expect("Invalid JSON in quotes.json");

    let state = Arc::new(Mutex::new(BotState {
        api: api.clone(),
        active_timers: HashMap::new(),
        quotes,
    }));

    let mut stream = api.stream();
    println!("Ralph Bot with debouncing is running...");
    
    while let Some(update) = stream.next().await {
        let update = update?;
        if let UpdateKind::Message(message) = update.kind {
            if let MessageKind::Text { ref data, .. } = message.kind {
                let chat_id = message.chat.id();
                let state_clone = Arc::clone(&state);
                let message_clone = message.clone();

                // Handle Commands
                if data.starts_with('/') {
                    let mut s = state.lock().await;
                    
                    // Cancel any active debounce timer for this chat when a command is issued
                    if let Some(handle) = s.active_timers.remove(&chat_id) {
                        handle.abort();
                    }

                    let response: String = if data.starts_with("/add ") {
                        let new_quote = data[5..].trim().to_string();
                        if !new_quote.is_empty() {
                            s.quotes.push(new_quote);
                            let _ = fs::write("quotes.json", serde_json::to_string_pretty(&s.quotes).unwrap());
                            "I added it to my brain! *points to head*".to_string()
                        } else {
                            "Add what? I forgot.".to_string()
                        }
                    } else if data == "/list" {
                        if s.quotes.is_empty() {
                            "My brain is empty!".to_string()
                        } else {
                            format!("I know these things:\n{}", s.quotes.join("\n"))
                        }
                    } else if data == "/clear" {
                        s.quotes.clear();
                        let _ = fs::write("quotes.json", "[]");
                        "I cleaned my brain with a juice box!".to_string()
                    } else if data == "/start" {
                        "Hi! I'm Ralph! You can /add quotes, /list them, or /clear them. Or just talk to me!".to_string()
                    } else {
                        "That's a funny word!".to_string()
                    };

                    let _ = s.api.send(message.text_reply(response)).await;
                    continue;
                }

                println!("Received message from {}: {}", message.from.first_name, data);
                
                let mut s = state.lock().await;
                
                // Cancel existing timer if any
                if let Some(handle) = s.active_timers.remove(&chat_id) {
                    handle.abort();
                }

                // Start a new debounce timer
                let handle = tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    
                    let mut s = state_clone.lock().await;
                    s.active_timers.remove(&chat_id);
                    
                    let response = {
                        let mut rng = rand::thread_rng();
                        if let Some(quote) = s.quotes.choose(&mut rng) {
                            quote.clone()
                        } else {
                            "I'm a brick!".to_string()
                        }
                    };

                    if let Err(e) = s.api.send(message_clone.text_reply(response)).await {
                        eprintln!("Error sending message: {}", e);
                    }
                });

                s.active_timers.insert(chat_id, handle);
            }
        }
    }
    Ok(())
}
