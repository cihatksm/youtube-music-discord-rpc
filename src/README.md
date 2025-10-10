# YouTube Music Discord RPC - Modular Architecture

This project is an Electron application that provides Discord Rich Presence support for YouTube Music. The project has a modular structure, separated into different components for ease of maintenance and development.

## 📁 Project Structure

```
src/
├── app.mjs                    # Main application class
├── modules/                   # Business logic modules
│   ├── discord-rpc.mjs       # Discord RPC management
│   └── music-manager.mjs     # Music data management
├── ui/                       # User interface modules
│   ├── widget.mjs           # Music widget JavaScript logic
│   ├── tray.mjs             # System tray management
│   ├── window-manager.mjs   # Main window management
│   └── templates/           # UI templates
│       ├── widget.html      # Widget HTML structure
│       ├── widget.css       # Widget styles
│       └── widget.js        # Widget client-side JavaScript
└── utils/                    # Utility tools
    ├── config.mjs           # Application configuration
    └── update-manager.mjs   # Update control
```

## 🔧 Modules

### Core Modules

- **Application (`app.mjs`)**: Main application class that coordinates all modules
- **DiscordRPCManager**: Manages Discord Rich Presence connection
- **MusicManager**: Coordinates music data between Discord RPC and Widget

### UI Modules

- **WindowManager**: Main window creation and management
- **WidgetManager**: Music widget creation and control
- **TrayManager**: System tray menu and functions
- **Widget Templates**: Separate widget templates in HTML/CSS/JS files

### Utility Modules

- **UpdateManager**: Automatic update control
- **Config**: Application settings and configuration

## 🚀 Getting Started

```bash
# Development mode
npm run dev

# Production build
npm run build

# Start application
npm start
```

## 🎯 Features

- **Modular Structure**: Each component in separate files, independent development
- **Discord RPC Integration**: Display currently playing music information on Discord
- **Music Widget**: Small music information window on desktop
- **System Tray**: Background operation support
- **Global Shortcuts**: Quick access keys
- **Automatic Updates**: New version checking
- **Window State Memory**: Save application position and size

## 🔧 Development

### Adding New Features

1. Add new file to appropriate module folder
2. Import module in main `app.mjs` file
3. Add new settings to `config.mjs` file if necessary

### Module Structure

Each module follows this structure:

- Uses ES6 class structure
- Takes dependencies in constructor
- Provides functionality through public methods
- Uses default export

## 📝 Contributing

1. Maintain modular structure for new features
2. Ensure each module has a single responsibility
3. Use config file instead of hardcoded values
4. Add error handling

## 🔄 Migration Guide

Migration from old `server.mjs` file to new modular structure:

- All main code moved to `src/app.mjs`
- Functions converted to class methods
- Global variables became class properties
- IPC handlers distributed to relevant modules
