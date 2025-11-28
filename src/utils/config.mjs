const APP_CONFIG = {
    discord: {
        clientId: "1380509208176365789"
    },

    music: {
        url: "https://music.youtube.com"
    },

    widget: {
        defaultPosition: {
            width: 300,
            height: 160,
            offsetX: 320,
            offsetY: 20
        }
    },

    shortcuts: {
        toggleWidget: 'Ctrl+Shift+W',
        showMainWindow: 'Ctrl+Shift+M'
    },

    window: {
        getSavedBounds: (screenHeight, screenWidth) => ({
            width: screenHeight <= 720 ? screenWidth : screenHeight <= 1080 ? Math.floor(screenWidth / 3 * 2) : Math.floor(screenWidth / 2),
            height: screenHeight <= 720 ? screenHeight : screenHeight <= 1080 ? Math.floor(screenHeight / 3 * 2) : Math.floor(screenHeight / 2),
            x: undefined,
            y: undefined
        })
    },

    development: {
        isDev: process.env.npm_lifecycle_event === 'dev'
    }
};

export default APP_CONFIG;