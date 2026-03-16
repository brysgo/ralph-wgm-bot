# Ralph WGM Bot (Wisdom of Ralph)

A Telegram bot that brings the quirky wisdom of Ralph Wiggum to your chats. It features a smart 10-second "global debounce" timer: Ralph waits for silence before piping up with a random quote, ensuring he doesn't interrupt busy conversations (or just waits until everyone's finished!).

## Features

- **Wisdom Debounce:** Ralph only speaks after 10 seconds of chat inactivity.
- **Quote Management:** Easily add, list, and clear Ralph's "brain" via Telegram commands.
- **CLI Service Management:** Built-in commands to install, start, and manage the bot as a systemd service.
- **Onboarding:** Interactive setup for quick configuration.

## Getting Started

### Prerequisites

- [Rust](https://rustup.rs/) (latest stable)
- A Telegram Bot Token (get one from [@BotFather](https://t.me/BotFather))

### Installation

1. **Clone the repository:**
   ```bash
   git clone https://github.com/yourusername/ralph-wgm-bot.git
   cd ralph-wgm-bot
   ```

2. **Onboard:**
   Set up your bot token interactively.
   ```bash
   cargo run -- onboard
   ```

3. **Run the bot:**
   ```bash
   cargo run -- run
   ```

## Running as a Service (Linux)

Ralph can be installed as a background service using systemd.

1. **Build the release binary:**
   ```bash
   cargo build --release
   ```

2. **Install the service:**
   ```bash
   sudo ./target/release/ralph-wgm-bot install
   ```

3. **Start the service:**
   ```bash
   sudo ./target/release/ralph-wgm-bot start
   ```

4. **Check status:**
   ```bash
   sudo ./target/release/ralph-wgm-bot status
   ```

## Bot Commands

- `/botstart` or `/help` - Show help information.
- `/add <quote>` - Add a new quote to Ralph's brain.
- `/list` - List all currently known quotes.
- `/clear` - Clear all quotes (with juice box power!).

## CLI Reference

```text
Usage: ralph-wgm-bot [COMMAND]

Commands:
  run        Run the bot (default)
  install    Install the bot as a systemd service
  uninstall  Uninstall the systemd service
  start      Start the systemd service
  stop       Stop the systemd service
  status     Check the status of the systemd service
  onboard    Interactively set up the .env file
  help       Print this message or the help of the given subcommand(s)
```

## Troubleshooting

- **Ralph is silent in groups:** Ensure "Privacy Mode" is **DISABLED** for your bot via [@BotFather](https://t.me/BotFather).
- **Service fails to start:** Check logs using `journalctl -u ralph-wgm-bot -f`.

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.
