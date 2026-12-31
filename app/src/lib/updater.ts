// The app's own update (Tauri's updater on the desktops, the APK on Android).

import { createGithubUpdater } from '@3pino/app-kit-web/updater';

export const updater = createGithubUpdater({ repo: '3pino/hastrok' });
