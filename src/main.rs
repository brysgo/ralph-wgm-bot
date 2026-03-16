use std::env;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use std::io::{self, Write};
use teloxide::prelude::*;
use teloxide::utils::command::BotCommands;
use teloxide::types::{ReplyParameters, MessageId};
use rand::seq::SliceRandom;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use std::fs;
use serde_json;
use clap::{Parser, Subcommand};
use std::process::Command as ShellCommand;

#[derive(Parser)]
#[command(name = "ralph-wgm-bot")]
#[command(about = "A Telegram bot that reminds you of Ralph's wisdom.", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Run the bot (default)
    Run,
    /// Install the bot as a systemd service
    Install,
    /// Uninstall the systemd service
    Uninstall,
    /// Start the systemd service
    Start,
    /// Stop the systemd service
    Stop,
    /// Check the status of the systemd service
    Status,
    /// Interactively set up the .env file
    Onboard,
}

struct BotState {
    active_timers: HashMap<ChatId, JoinHandle<()>>,
    quotes: Vec<String>,
}

#[derive(BotCommands, Clone)]
#[command(rename_rule = "lowercase", description = "These commands are supported:")]
enum BotCommand {
    #[command(description = "display this text.")]
    Help,
    #[command(description = "start the bot.")]
    BotStart,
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
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Install) => install_service()?,
        Some(Commands::Uninstall) => uninstall_service()?,
        Some(Commands::Start) => manage_service("start")?,
        Some(Commands::Stop) => manage_service("stop")?,
        Some(Commands::Status) => manage_service("status")?,
        Some(Commands::Onboard) => onboard()?,
        Some(Commands::Run) | None => run_bot().await?,
    }

    Ok(())
}

fn onboard() -> Result<(), anyhow::Error> {
    println!("Welcome to Ralph WGM Bot Onboarding!");
    
    if fs::metadata(".env").is_ok() {
        print!(".env file already exists. Overwrite? (y/N): ");
        io::stdout().flush()?;
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        if !input.trim().eq_ignore_ascii_case("y") {
            println!("Onboarding cancelled.");
            return Ok(());
        }
    }

    print!("Enter your Telegram Bot Token: ");
    io::stdout().flush()?;
    let mut token = String::new();
    io::stdin().read_line(&mut token)?;
    let token = token.trim();

    if token.is_empty() {
        return Err(anyhow::anyhow!("Token cannot be empty."));
    }

    fs::write(".env", format!("TELEGRAM_BOT_TOKEN={}\n", token))?;
    println!(".env file created successfully!");
    
    Ok(())
}

fn install_service() -> Result<(), anyhow::Error> {
    let exe_path = env::current_exe()?;
    let current_dir = env::current_dir()?;
    let user = env::var("USER").unwrap_or_else(|_| "root".to_string());
    
    let service_content = format!(
        "[Unit]
Description=Ralph WGM Bot Service
After=network.target

[Service]
Type=simple
User={user}
WorkingDirectory={dir}
ExecStart={exe} run
Restart=always
RestartSec=5
EnvironmentFile={dir}/.env

[Install]
WantedBy=multi-user.target
",
        user = user,
        dir = current_dir.display(),
        exe = exe_path.display()
    );

    let service_path = "/etc/systemd/system/ralph-wgm-bot.service";
    
    println!("Creating service file at {}...", service_path);
    if let Err(e) = fs::write(service_path, service_content) {
        eprintln!("Failed to write service file: {}. Try running with sudo.", e);
        return Err(anyhow::anyhow!(e));
    }

    println!("Reloading systemd daemon...");
    ShellCommand::new("systemctl").arg("daemon-reload").status()?;
    
    println!("Enabling ralph-wgm-bot service...");
    ShellCommand::new("systemctl").arg("enable").arg("ralph-wgm-bot").status()?;
    
    println!("Service installed and enabled successfully!");
    println!("Run 'ralph-wgm-bot start' to start it.");
    
    Ok(())
}

fn uninstall_service() -> Result<(), anyhow::Error> {
    println!("Stopping and disabling service...");
    let _ = ShellCommand::new("systemctl").arg("stop").arg("ralph-wgm-bot").status();
    let _ = ShellCommand::new("systemctl").arg("disable").arg("ralph-wgm-bot").status();
    
    let service_path = "/etc/systemd/system/ralph-wgm-bot.service";
    if fs::metadata(service_path).is_ok() {
        println!("Removing service file...");
        fs::remove_file(service_path)?;
    }
    
    println!("Reloading systemd daemon...");
    ShellCommand::new("systemctl").arg("daemon-reload").status()?;
    
    println!("Service uninstalled successfully!");
    Ok(())
}

fn manage_service(action: &str) -> Result<(), anyhow::Error> {
    println!("Executing 'systemctl {} ralph-wgm-bot'...", action);
    let status = ShellCommand::new("systemctl")
        .arg(action)
        .arg("ralph-wgm-bot")
        .status()?;
    
    if !status.success() {
        eprintln!("Failed to {} service. Try running with sudo.", action);
    }
    Ok(())
}

async fn run_bot() -> Result<(), anyhow::Error> {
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
                .filter_command::<BotCommand>()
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
    cmd: BotCommand,
    state: Arc<Mutex<BotState>>,
) -> ResponseResult<()> {
    let chat_id = msg.chat.id;
    let msg_id = msg.id;
    
    let from_user = msg.from.as_ref().map(|u| u.first_name.as_str()).unwrap_or("Unknown");
    println!("[{}] Received command from {}.", chat_id, from_user);

    let response = match cmd {
        BotCommand::Help | BotCommand::BotStart => {
            "Hi! I'm Ralph! You can /add quotes, /list them, or /clear them. Or just talk to me!".to_string()
        }
        BotCommand::Add(quote) => {
            let mut s = state.lock().await;
            if !quote.is_empty() {
                s.quotes.push(quote);
                let _ = fs::write("quotes.json", serde_json::to_string_pretty(&s.quotes).unwrap());
                "I added it to my brain! *points to head*".to_string()
            } else {
                "Add what? I forgot.".to_string()
            }
        }
        BotCommand::List => {
            let s = state.lock().await;
            if s.quotes.is_empty() {
                "My brain is empty!".to_string()
            } else {
                format!("I know these things:\n{}", s.quotes.join("\n"))
            }
        }
        BotCommand::Clear => {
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
