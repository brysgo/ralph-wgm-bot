use std::env;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use teloxide::prelude::*;
use teloxide::utils::command::BotCommands;
use teloxide::types::{ReplyParameters, MessageId};
use rand::seq::SliceRandom;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use std::fs;
use serde_json;

struct BotState {
    active_timers: HashMap<ChatId, JoinHandle<()>>,
    quotes: Vec<String>,
}

#[derive(BotCommands, Clone)]
#[command(rename_rule = "lowercase", description = "These commands are supported:")]
enum Command {
    #[command(description = "display this text.")]
    Help,
    #[command(description = "start the bot.")]
    Start,
    #[command(description = "add a new quote.")]
    Add(String),
    #[command(description = "list all quotes.")]
    List,
    #[command(description = "clear all quotes.")]
    Clear,
}

#[tokio::main]
async fn main() -> Result<(), anyhow::Error> {
    dotenv::dotenv().ok();
    
    let token = env::var("TELEGRAM_BOT_TOKEN")
        .or_else(|_| env::var("TELOXIDE_TOKEN"))
        .expect("TELEGRAM_BOT_TOKEN must be set. Check your .env file.");
    
    let bot = Bot::new(token);

    let me = bot.get_me().await?;
    println!("Logged in as @{}", me.username());
    println!("--- IMPORTANT: Check if Privacy Mode is DISABLED for @{} via @BotFather if Ralph is silent in groups! ---", me.username());

    let quotes_json = fs::read_to_string("quotes.json").unwrap_or_else(|_| "[]".to_string());
    let quotes: Vec<String> = serde_json::from_str(&quotes_json).unwrap_or_default();

    let state = Arc::new(Mutex::new(BotState {
        active_timers: HashMap::new(),
        quotes,
    }));

    println!("Ralph Bot with 10s global debounce is running...");

    let handler = Update::filter_message()
        .branch(
            dptree::entry()
                .filter_command::<Command>()
                .endpoint(handle_command),
        )
        .branch(dptree::endpoint(handle_message));

    Dispatcher::builder(bot, handler)
        .dependencies(dptree::deps![state, me])
        .enable_ctrlc_handler()
        .build()
        .dispatch()
        .await;

    Ok(())
}

async fn reset_debounce(
    bot: Bot,
    chat_id: ChatId,
    msg_id: MessageId,
    state: Arc<Mutex<BotState>>,
) {
    let mut s = state.lock().await;

    // Cancel any existing timer for this chat
    if let Some(handle) = s.active_timers.remove(&chat_id) {
        println!("[{}] Activity detected. Resetting timer...", chat_id);
        handle.abort();
    } else {
        println!("[{}] First activity detected. Starting 10s timer...", chat_id);
    }

    let state_clone = Arc::clone(&state);
    let bot_clone = bot.clone();

    // Start a new 10-second debounce timer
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

        println!("[{}] Timer finished! Sending Ralph message...", chat_id);
        if let Err(e) = bot_clone.send_message(chat_id, response).reply_parameters(ReplyParameters::new(msg_id)).await {
            eprintln!("Error sending Ralph message to {}: {}", chat_id, e);
        }
    });

    s.active_timers.insert(chat_id, handle);
}

async fn handle_command(
    bot: Bot,
    msg: Message,
    cmd: Command,
    state: Arc<Mutex<BotState>>,
) -> ResponseResult<()> {
    let chat_id = msg.chat.id;
    let msg_id = msg.id;
    
    let from_user = msg.from.as_ref().map(|u| u.first_name.as_str()).unwrap_or("Unknown");
    println!("[{}] Received command from {}.", chat_id, from_user);

    let response = match cmd {
        Command::Help | Command::Start => {
            "Hi! I'm Ralph! You can /add quotes, /list them, or /clear them. Or just talk to me!".to_string()
        }
        Command::Add(quote) => {
            let mut s = state.lock().await;
            if !quote.is_empty() {
                s.quotes.push(quote);
                let _ = fs::write("quotes.json", serde_json::to_string_pretty(&s.quotes).unwrap());
                "I added it to my brain! *points to head*".to_string()
            } else {
                "Add what? I forgot.".to_string()
            }
        }
        Command::List => {
            let s = state.lock().await;
            if s.quotes.is_empty() {
                "My brain is empty!".to_string()
            } else {
                format!("I know these things:\n{}", s.quotes.join("\n"))
            }
        }
        Command::Clear => {
            let mut s = state.lock().await;
            s.quotes.clear();
            let _ = fs::write("quotes.json", "[]");
            "I cleaned my brain with a juice box!".to_string()
        }
    };

    bot.send_message(chat_id, response).reply_parameters(ReplyParameters::new(msg.id)).await?;
    
    // Commands also reset the debounce timer
    reset_debounce(bot, chat_id, msg_id, state).await;
    
    Ok(())
}

async fn handle_message(
    bot: Bot,
    msg: Message,
    state: Arc<Mutex<BotState>>,
) -> ResponseResult<()> {
    let chat_id = msg.chat.id;
    let msg_id = msg.id;

    let from_user = msg.from.as_ref().map(|u| u.first_name.as_str()).unwrap_or("Unknown");
    println!("[{}] Received activity from {}.", chat_id, from_user);

    // Reset debounce for ANY message (text, photo, etc.)
    reset_debounce(bot, chat_id, msg_id, state).await;

    Ok(())
}
